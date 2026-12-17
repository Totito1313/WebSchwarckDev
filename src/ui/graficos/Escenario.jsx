// Estudio de gráficos: el lienzo que se toca. Debajo va la página pintada por el
// motor; encima, solo el marco de la pieza elegida, las guías y, al escribir, el
// cuadro de texto. Nada de lo de encima sale en el archivo.
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { ArrowRotateRight } from '@gravity-ui/icons';
import { useStudio } from './estado.jsx';
import { fontOf, layoutText, paletteOf, renderPage, sizeOf, weightOf } from './motor.js';

const rad = (d) => ((d || 0) * Math.PI) / 180;
const turnBy = (x, y, deg) => {
  const a = rad(deg);
  return [x * Math.cos(a) - y * Math.sin(a), x * Math.sin(a) + y * Math.cos(a)];
};
/** La caja sin girar que encierra una pieza girada. */
function boundsOf(el) {
  const { w, h } = sizeOf(el);
  const c = Math.abs(Math.cos(rad(el.rot)));
  const s = Math.abs(Math.sin(rad(el.rot)));
  const bw = w * c + h * s;
  const bh = w * s + h * c;
  return { l: el.x - bw / 2, r: el.x + bw / 2, t: el.y - bh / 2, b: el.y + bh / 2, x: el.x, y: el.y };
}
/** La pieza que hay bajo un punto; los adornos se miran los últimos. */
function hit(page, x, y, slack) {
  const test = (el) => {
    const { w, h } = sizeOf(el);
    const [dx, dy] = turnBy(x - el.x, y - el.y, -(el.rot || 0));
    return Math.abs(dx) <= w / 2 + slack && Math.abs(dy) <= h / 2 + slack;
  };
  const free = page.els.filter((e) => !e.hidden && !e.locked).reverse();
  return free.find((e) => e.type !== 'deco' && test(e)) || free.find((e) => e.type === 'deco' && test(e)) || null;
}

const CORNERS = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
const SIDES = { text: [[-1, 0], [1, 0]], image: [[-1, 0], [1, 0], [0, -1], [0, 1]], shape: [[-1, 0], [1, 0], [0, -1], [0, 1]], deco: [[-1, 0], [1, 0], [0, -1], [0, 1]] };

/** Lo que cambia en una pieza al tirar de una esquina (escala) o de un lado (ancho o alto). */
function resized(el, [hx, hy], px, py) {
  const { w, h } = sizeOf(el);
  const side = !hx || !hy;
  // El punto contrario se queda quieto. Los textos, al ensanchar, se quedan por arriba.
  const ay = side && el.type === 'text' ? -h / 2 : (-hy * h) / 2;
  const [ox, oy] = turnBy((-hx * w) / 2, ay, el.rot);
  const A = [el.x + ox, el.y + oy];
  const [vx, vy] = turnBy(px - A[0], py - A[1], -(el.rot || 0));
  let patch;
  if (side) {
    patch = hx ? { w: Math.max(24, vx * hx) } : { h: Math.max(24, vy * hy) };
  } else {
    const d = [hx * w, hy * h];
    const k = Math.max(24 / Math.max(w, h), (vx * d[0] + vy * d[1]) / (d[0] ** 2 + d[1] ** 2));
    if (el.type === 'text') patch = { size: el.size * k, w: el.w * k };
    else if (el.type === 'chip') patch = { size: el.size * k };
    else if (el.type === 'brand') patch = { h: el.h * k };
    else if (el.type === 'phone') patch = { w: el.w * k };
    else patch = { w: el.w * k, h: el.h * k };
  }
  const next = { ...el, ...patch };
  const s = sizeOf(next);
  const cy = side && el.type === 'text' ? s.h / 2 : (hy * s.h) / 2;
  const [nx, ny] = turnBy((hx * s.w) / 2, cy, el.rot);
  return { ...patch, x: A[0] + nx, y: A[1] + ny };
}

export function Escenario() {
  const s = useStudio();
  const { page, format, images, tick, element, editing } = s;
  const boxRef = useRef(null);
  const canvasRef = useRef(null);
  const [zoom, setZoom] = useState(0);
  const [guides, setGuides] = useState([]);
  const [busy, setBusy] = useState(null); // mover | medir | girar
  const drag = useRef(null);

  // La página ocupa todo el hueco que hay, sin pasarse.
  useLayoutEffect(() => {
    const box = boxRef.current;
    const fit = () => {
      const pad = box.clientWidth < 640 ? 28 : 72;
      setZoom(Math.max(0.05, Math.min((box.clientWidth - pad) / format.w, (box.clientHeight - pad) / format.h)));
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(box);
    return () => ro.disconnect();
  }, [format]);

  useEffect(() => {
    const c = canvasRef.current;
    if (!c || !zoom) return;
    const k = Math.min(1.5, zoom * Math.min(2, devicePixelRatio || 1));
    const [w, h] = [Math.round(format.w * k), Math.round(format.h * k)];
    if (c.width !== w || c.height !== h) Object.assign(c, { width: w, height: h });
    renderPage(c.getContext('2d'), page, format, images, { skip: editing });
  }, [page, format, images, zoom, tick, editing]);

  const at = useCallback((e) => {
    const r = canvasRef.current.getBoundingClientRect();
    return [(e.clientX - r.left) / zoom, (e.clientY - r.top) / zoom];
  }, [zoom]);

  /** Acerca la pieza a los bordes y centros de la página y de las demás. */
  const snap = (el, x, y) => {
    const near = 7 / zoom;
    const b = boundsOf({ ...el, x, y });
    const [W, H] = [format.w, format.h];
    const m = Math.round(Math.min(W, H) * 0.08);
    const vs = [0, m, W / 2, W - m, W];
    const hs = [0, m, H / 2, H - m, H];
    for (const o of page.els) {
      if (o.id === el.id || o.hidden || o.locked || o.type === 'deco') continue;
      const q = boundsOf(o);
      vs.push(q.l, q.x, q.r);
      hs.push(q.t, q.y, q.b);
    }
    const best = (lines, mine) => {
      let out = null;
      for (const line of lines) for (const v of mine) if (Math.abs(line - v) < near && (!out || Math.abs(line - v) < Math.abs(out.by))) out = { by: line - v, line };
      return out;
    };
    const vx = best(vs, [b.l, b.x, b.r]);
    const vy = best(hs, [b.t, b.y, b.b]);
    setGuides([vx && { v: vx.line }, vy && { h: vy.line }].filter(Boolean));
    return [x + (vx?.by || 0), y + (vy?.by || 0)];
  };

  const begin = (e, mode, extra) => {
    e.preventDefault();
    e.stopPropagation();
    boxRef.current.setPointerCapture(e.pointerId);
    drag.current = { mode, from: at(e), cx: e.clientX, cy: e.clientY, moved: false, key: `${mode}:${Date.now()}`, ...extra };
  };

  const onDown = (e) => {
    if (e.button || editing) {
      if (editing) s.edit(null);
      return;
    }
    const [x, y] = at(e);
    const inside = x >= 0 && y >= 0 && x <= format.w && y <= format.h;
    // Si la elegida está bajo el dedo, se sigue con ella aunque otra la tape.
    const [dx, dy] = element ? turnBy(x - element.x, y - element.y, -(element.rot || 0)) : [0, 0];
    const size = element && sizeOf(element);
    const onSelected = element && !element.locked && Math.abs(dx) <= size.w / 2 && Math.abs(dy) <= size.h / 2;
    const found = inside || onSelected ? hit(page, x, y, 6 / zoom) : null;
    const target = onSelected && (!found || found.type === 'deco' || found.id === element.id) ? element : found;
    if (!target) {
      s.select(null);
      return;
    }
    const was = target.id === s.selected;
    if (!was) s.select(target.id);
    // Un adorno grande ocupa media página: el primer toque lo elige y el segundo lo mueve.
    if (target.type === 'deco' && !was) return;
    begin(e, 'mover', { el: target, was });
  };

  const onMove = (e) => {
    const d = drag.current;
    if (!d) return;
    if (!d.moved && Math.hypot(e.clientX - d.cx, e.clientY - d.cy) < 4) return;
    if (!d.moved) {
      d.moved = true;
      setBusy(d.mode);
    }
    const [x, y] = at(e);
    const { el } = d;
    let patch;
    if (d.mode === 'mover') {
      const [nx, ny] = snap(el, el.x + x - d.from[0], el.y + y - d.from[1]);
      patch = { x: nx, y: ny };
    } else if (d.mode === 'medir') patch = resized(el, d.handle, x, y);
    else {
      let a = (Math.atan2(y - el.y, x - el.x) * 180) / Math.PI + (d.up ? 90 : -90);
      a = ((a + 540) % 360) - 180;
      const step = Math.round(a / 45) * 45;
      if (Math.abs(a - step) < 3) a = step;
      patch = { rot: Math.round(a * 10) / 10 };
    }
    const rounded = Object.fromEntries(Object.entries(patch).map(([k, v]) => [k, Math.round(v * 100) / 100]));
    s.onPage((p) => ({ ...p, els: p.els.map((q) => (q.id === el.id ? { ...q, ...rounded } : q)) }), d.key);
    d.last = rounded;
  };

  const onUp = () => {
    const d = drag.current;
    drag.current = null;
    setGuides([]);
    setBusy(null);
    // Un toque sobre un texto que ya estaba elegido: a escribir.
    if (d?.mode === 'mover' && !d.moved && d.was && d.el.type === 'text') s.edit(d.el.id);
  };

  const size = element ? sizeOf(element) : null;
  // El giro va debajo de la pieza; si ahí se sale de la vista, encima.
  const below = element ? element.y + turnBy(0, size.h / 2, element.rot)[1] : 0;
  const flip = below * zoom > format.h * zoom - 30;
  const small = size && Math.min(size.w, size.h) * zoom < 46;
  return (
    <div ref={boxRef} className="gr-stage" onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp}>
      <div className="gr-sheet" style={{ width: format.w * zoom, height: format.h * zoom }}>
        <canvas ref={canvasRef} className="gr-canvas" role="img" aria-label={`Página ${s.pageIndex + 1}`} />
        {guides.map((g) => ('v' in g ? <i key={`v${g.v}`} className="gr-guide gr-guide--v" style={{ left: g.v * zoom }} /> : <i key={`h${g.h}`} className="gr-guide gr-guide--h" style={{ top: g.h * zoom }} />))}
        {element && !editing && !element.hidden && (
          <div
            className="gr-frame"
            data-locked={element.locked || undefined}
            data-busy={busy || undefined}
            style={{ left: element.x * zoom, top: element.y * zoom, width: size.w * zoom, height: size.h * zoom, transform: `translate(-50%, -50%) rotate(${element.rot || 0}deg)` }}
          >
            {!element.locked && (
              <>
                {CORNERS.map((c) => (
                  <b key={c.join()} className="gr-knob" data-flip={c[0] * c[1] < 0 || undefined} style={{ left: `${(c[0] + 1) * 50}%`, top: `${(c[1] + 1) * 50}%` }} onPointerDown={(e) => begin(e, 'medir', { el: element, handle: c })} />
                ))}
                {!small && (SIDES[element.type] || []).map((c) => (
                  <b key={c.join()} className="gr-knob gr-knob--side" data-axis={c[0] ? 'x' : 'y'} style={{ left: `${(c[0] + 1) * 50}%`, top: `${(c[1] + 1) * 50}%` }} onPointerDown={(e) => begin(e, 'medir', { el: element, handle: c })} />
                ))}
                <b className="gr-turn" data-up={flip || undefined} onPointerDown={(e) => begin(e, 'girar', { el: element, up: flip })}>
                  <ArrowRotateRight />
                </b>
              </>
            )}
            {busy === 'girar' && <em className="gr-readout" style={{ transform: `translateX(-50%) rotate(${-(element.rot || 0)}deg)` }}>{Math.round(element.rot || 0)}°</em>}
          </div>
        )}
        {editing && <Escribir key={editing} zoom={zoom} />}
      </div>
    </div>
  );
}

/** El cuadro para escribir, con la misma letra, tamaño y giro que el texto del lienzo. */
function Escribir({ zoom }) {
  const s = useStudio();
  const el = s.page.els.find((e) => e.id === s.editing);
  const ref = useRef(null);
  useEffect(() => {
    const box = ref.current;
    if (!box) return;
    box.focus({ preventScroll: true });
    box.select();
  }, []);
  if (!el) return null;
  const { h } = layoutText(el);
  const ink = paletteOf(s.page);
  return (
    <textarea
      ref={ref}
      className="gr-write"
      aria-label="Texto"
      value={el.text}
      spellCheck="false"
      onPointerDown={(e) => e.stopPropagation()}
      onChange={(e) => s.patchEl(el.id, { text: e.target.value }, 'write')}
      onBlur={() => {
        s.edit(null);
        if (!el.text.trim()) s.removeEl(el.id);
      }}
      onKeyDown={(e) => e.key === 'Escape' && ref.current.blur()}
      style={{
        left: el.x * zoom,
        top: el.y * zoom,
        width: el.w * zoom,
        height: h * zoom,
        transform: `translate(-50%, -50%) rotate(${el.rot || 0}deg)`,
        font: `${weightOf(el.font, el.weight)} ${el.size * zoom}px/${el.lh ?? 1.1} ${fontOf(el.font).css}`,
        letterSpacing: `${(el.tracking || 0)}em`,
        textAlign: el.align || 'left',
        textTransform: el.upper ? 'uppercase' : 'none',
        color: el.color || (el.role === 'subtitle' ? ink.sub : ink.title),
      }}
    />
  );
}
