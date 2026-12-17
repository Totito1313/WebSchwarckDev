// Estudio de gráficos: el diseño abierto, con deshacer, rehacer y guardado solo.
import { createContext, useCallback, useContext, useEffect, useMemo, useReducer, useRef, useState } from 'react';
import { createImages, saveDesign } from './almacen.js';
import { kitOf, otherShot } from './contenido.js';
import { fontsOf, formatOf, layoutText, loadFonts } from './motor.js';
import { PIECES, buildPage, contentOf, newId, templatesFor } from './plantillas.js';

const Ctx = createContext(null);
export const useStudio = () => useContext(Ctx);

const LIMIT = 80;
function reducer(state, act) {
  switch (act.type) {
    case 'change': {
      const design = act.fn(state.design);
      if (design === state.design) return state;
      // Los toques seguidos del mismo control (arrastrar, escribir) son un solo paso al deshacer.
      const same = act.key && act.key === state.key && act.at - state.at < 900;
      return { design, past: same ? state.past : [...state.past, state.design].slice(-LIMIT), future: [], key: act.key || null, at: act.at };
    }
    case 'undo': {
      if (!state.past.length) return state;
      return { design: state.past.at(-1), past: state.past.slice(0, -1), future: [state.design, ...state.future], key: null, at: 0 };
    }
    case 'redo': {
      if (!state.future.length) return state;
      return { design: state.future[0], past: [...state.past, state.design], future: state.future.slice(1), key: null, at: 0 };
    }
    default:
      return state;
  }
}

/** Si un texto cambia de alto, crece hacia abajo: su borde de arriba no se mueve. */
export function patched(el, patch) {
  const next = { ...el, ...patch };
  if (el.type !== 'text' || patch.y !== undefined) return next;
  const grown = (layoutText(next).h - layoutText(el).h) / 2;
  if (!grown) return next;
  const a = ((next.rot || 0) * Math.PI) / 180;
  return { ...next, x: next.x - Math.sin(a) * grown, y: next.y + Math.cos(a) * grown };
}

/** Cambia una pieza de la página. Si el titular crece o encoge, el subtítulo que lleva debajo lo sigue. */
export function patchPage(page, id, patch) {
  const el = page.els.find((e) => e.id === id);
  if (!el) return page;
  const next = patched(el, patch);
  const moved = el.type === 'text' && el.role === 'title' && patch.y === undefined ? layoutText(next).h - layoutText(el).h : 0;
  return { ...page, els: page.els.map((e) => (e.id === id ? next : moved && e.role === 'subtitle' && e.y > el.y ? { ...e, y: e.y + moved } : e)) };
}

export function StudioProvider({ initial, apps, children }) {
  const [state, dispatch] = useReducer(reducer, { design: initial, past: [], future: [], key: null, at: 0 });
  const { design } = state;
  const [pageAt, setPageAt] = useState(0);
  const [selected, setSelected] = useState(null);
  const [editing, setEditing] = useState(null);
  const [tick, setTick] = useState(0);
  const [saved, setSaved] = useState('saved');

  const images = useMemo(() => createImages(apps), [apps]);
  const app = apps.find((a) => a.id === design.app) || apps[0];
  const kit = useMemo(() => kitOf(app), [app]);
  const format = formatOf(design.format);
  const index = Math.min(pageAt, design.pages.length - 1);
  const page = design.pages[index];
  const element = page.els.find((e) => e.id === selected) || null;

  // Llega una imagen o una letra: se repinta una vez por fotograma.
  useEffect(() => {
    let id = 0;
    const bump = () => {
      cancelAnimationFrame(id);
      id = requestAnimationFrame(() => setTick((n) => n + 1));
    };
    const off = images.watch(bump);
    return () => {
      off();
      cancelAnimationFrame(id);
    };
  }, [images]);
  const fonts = fontsOf(design.pages).join();
  useEffect(() => void loadFonts(fonts.split(',')).then(() => setTick((n) => n + 1)), [fonts]);

  // Se guarda solo, un momento después del último cambio.
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return undefined;
    }
    setSaved('saving');
    const t = setTimeout(() => saveDesign(design).then(() => setSaved('saved'), () => setSaved('error')), 500);
    return () => clearTimeout(t);
  }, [design]);

  const change = useCallback((fn, key) => dispatch({ type: 'change', fn, key, at: Date.now() }), []);

  const api = useMemo(() => {
    const onPage = (fn, key) => change((d) => {
      const at = Math.min(index, d.pages.length - 1);
      const next = fn(d.pages[at]);
      return next === d.pages[at] ? d : { ...d, pages: d.pages.map((p, i) => (i === at ? next : p)) };
    }, key);
    const add = (els, pick = true) => {
      const list = [els].flat();
      onPage((p) => ({ ...p, els: [...p.els, ...list] }));
      if (pick) setSelected(list.at(-1).id);
    };
    const place = (id, to) => onPage((p) => {
      const from = p.els.findIndex((e) => e.id === id);
      const at = to === 'front' ? p.els.length - 1 : to === 'back' ? 0 : Math.min(p.els.length - 1, Math.max(0, from + to));
      if (from < 0 || at === from) return p;
      const els = [...p.els];
      els.splice(at, 0, els.splice(from, 1)[0]);
      return { ...p, els };
    });
    const { W, H } = { W: format.w, H: format.h };
    const u = Math.min(W, H) / 1080;
    return {
      change,
      onPage,
      undo: () => dispatch({ type: 'undo' }),
      redo: () => dispatch({ type: 'redo' }),
      rename: (name) => change((d) => ({ ...d, name }), 'name'),

      // ── Piezas ──
      patchEl: (id, patch, key) => onPage((p) => patchPage(p, id, patch), key && `${id}:${key}`),
      add,
      addText: (o) => add(PIECES.text({ x: W / 2, y: H / 2, w: W * 0.8, size: 72 * u, align: 'center', ...o })),
      addChip: (o) => add(PIECES.chip({ x: W / 2, y: H / 2, size: 38 * u, text: 'Etiqueta', ...o })),
      addShape: (o) => add(PIECES.shape({ x: W / 2, y: H / 2, w: 420 * u, h: 420 * u, fill: kit.color, ...o })),
      addDeco: (deco, wide) => add(PIECES.deco({ deco, x: W / 2, y: H / 2, w: (wide ? 420 : 760) * u, h: (wide ? 110 : 760) * u, color: kit.color, seed: 5 + Math.floor(Math.random() * 900) })),
      addPhone: (shot) => add(PIECES.phone({ x: W / 2, y: H * 0.62, w: Math.min(W * 0.6, H * 0.36), shot })),
      addImage: (src, w, h, o) => {
        const k = Math.min((W * 0.7) / w, (H * 0.6) / h);
        add({ id: newId(), type: 'image', src, x: W / 2, y: H / 2, w: w * k, h: h * k, radius: 0.04, ...o });
      },
      addBrand: () => add({ id: newId(), type: 'brand', role: 'brand', src: kit.icon, fit: kit.iconFit, fill: kit.iconFill, text: app.name, weight: 600, w: 10, h: 84 * u, x: W / 2, y: H * 0.1 }),
      duplicateEl: (el) => add({ ...el, id: newId(), x: el.x + 36 * u, y: el.y + 36 * u, role: undefined }),
      removeEl: (id) => {
        onPage((p) => ({ ...p, els: p.els.filter((e) => e.id !== id) }));
        setSelected(null);
      },
      place,

      // ── Páginas ──
      setPage: (i) => {
        setSelected(null);
        setEditing(null);
        setPageAt(i);
      },
      addPage: () => {
        if (design.pages.length >= format.max) return;
        const n = design.pages.length;
        const t = templatesFor(format).find((x) => x.id === page.template) || templatesFor(format)[0];
        change((d) => ({ ...d, pages: [...d.pages.slice(0, index + 1), buildPage(t, format, kit, { n, keepBg: true, keep: { bg: page.bg } }), ...d.pages.slice(index + 1)] }));
        setSelected(null);
        setPageAt(index + 1);
      },
      duplicatePage: (i) => {
        change((d) => (d.pages.length >= format.max ? d : { ...d, pages: [...d.pages.slice(0, i + 1), { ...d.pages[i], id: newId(), els: d.pages[i].els.map((e) => ({ ...e, id: newId() })) }, ...d.pages.slice(i + 1)] }));
        setSelected(null);
        setPageAt(i + 1);
      },
      removePage: (i) => {
        change((d) => (d.pages.length < 2 ? d : { ...d, pages: d.pages.filter((_, at) => at !== i) }));
        setSelected(null);
        setPageAt((at) => Math.max(0, at > i || at === i ? at - (at === i && i === 0 ? 0 : 1) : at));
      },
      movePage: (i, by) => {
        const to = i + by;
        if (to < 0 || to >= design.pages.length) return;
        change((d) => {
          const pages = [...d.pages];
          pages.splice(to, 0, pages.splice(i, 1)[0]);
          return { ...d, pages };
        });
        setPageAt(to);
      },

      // ── Plantillas: cambian la composición y conservan textos y capturas ──
      applyTemplate: (template, all) => {
        change((d) => ({ ...d, pages: d.pages.map((p, i) => (all || i === index ? { ...buildPage(template, format, kit, { n: i, keep: contentOf(p) }), id: p.id } : p)) }));
        setSelected(null);
      },
      /** Una página por cada mensaje de la app, con las plantillas que se le pasen por turnos. */
      buildSeries: (templates) => {
        change((d) => ({ ...d, pages: kit.copy.slice(0, format.max).map((_, n) => ({ ...buildPage(templates[n % templates.length], format, kit, { n }), ...(templates.length > 1 ? { bg: d.pages[index]?.bg || { kind: 'galeria', id: 'estudio' } } : {}) })) }));
        setSelected(null);
        setPageAt(0);
      },
      setBackground: (bg, all, key) => change((d) => ({ ...d, pages: d.pages.map((p, i) => (all || i === index ? { ...p, bg: typeof bg === 'function' ? bg(p.bg || {}) : bg } : p)) }), key && `bg:${key}`),
      setShotsTheme: (dark) => change((d) => ({ ...d, dark, pages: d.pages.map((p) => ({ ...p, els: p.els.map((e) => (e.shot ? { ...e, shot: otherShot(e.shot, dark) } : e)) })) })),
    };
  }, [change, index, format, kit, app, design.pages.length, page]);

  const value = {
    ...api, design, page, pageIndex: index, format, app, apps, kit, images, tick, element, selected, editing, saved,
    select: setSelected,
    edit: setEditing,
    canUndo: state.past.length > 0,
    canRedo: state.future.length > 0,
  };
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

/** Un diseño nuevo para una app y un formato, listo para guardar. Las letras ya deben estar cargadas. */
export function newDesign(app, format, { template, name } = {}) {
  const kit = kitOf(app);
  const t = template || templatesFor(format)[0];
  return { id: newId(), name: name || `${format.name} de ${app.name}`, app: app.id, format: format.id, dark: true, pages: [buildPage(t, format, kit)], updatedAt: Date.now() };
}
