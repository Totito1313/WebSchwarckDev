// Panel: las direcciones y el paso de una pantalla a otra.
//
//   /admin/            Inicio
//   /apps/#app/parte   Apps
//   /admin/negocio/    Negocio
//   /admin/sitio/      Sitio web
//
// Las cuatro páginas cargan la misma aplicación: los enlaces internos no recargan,
// la pantalla que se va sale hacia un lado y la que entra llega del otro, según
// estén a la izquierda o a la derecha en la barra.
import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { Briefcase, Globe, House, LayoutCells } from '@gravity-ui/icons';

export const SECTIONS = [
  { id: 'inicio', label: 'Inicio', href: '/admin/', icon: House },
  { id: 'apps', label: 'Apps', href: '/apps/', icon: LayoutCells },
  { id: 'negocio', label: 'Negocio', href: '/admin/negocio/', icon: Briefcase },
  { id: 'sitio', label: 'Sitio web', href: '/admin/sitio/', icon: Globe },
];
export const PARTS = ['play', 'apk', 'novedades', 'resenas', 'graficos', 'pagina', 'datos'];

const LAST = 'panel:apps';
function lastApps() {
  try {
    return JSON.parse(localStorage.getItem(LAST) || '{}');
  } catch {
    return {};
  }
}

function parse() {
  const { pathname, hash } = location;
  if (pathname.startsWith('/apps')) {
    const [a, t] = hash.slice(1).split('/');
    // Si la app no existe (o la parte no es suya), Apps.jsx enseña la primera.
    const last = lastApps();
    return { section: 'apps', app: a || last.app || 'studio', part: PARTS.includes(t) ? t : (!a && last.part) || 'play' };
  }
  if (pathname.startsWith('/admin/negocio')) return { section: 'negocio' };
  if (pathname.startsWith('/admin/sitio')) return { section: 'sitio' };
  return { section: 'inicio' };
}

const Ctx = createContext(null);
export const useRoute = () => useContext(Ctx);

const INTERNAL = /^\/(admin\/(negocio\/|sitio\/)?|apps\/)$/;

export function Router({ children }) {
  const [route, setRoute] = useState(parse);

  const go = useCallback((href) => {
    if (new URL(href, location.href).href !== location.href) history.pushState(null, '', href);
    setRoute(parse());
  }, []);

  useEffect(() => {
    const sync = () => setRoute(parse());
    addEventListener('popstate', sync);
    addEventListener('hashchange', sync);
    // Cualquier enlace a una página del panel se abre sin recargar.
    const onClick = (e) => {
      if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      const a = e.target.closest?.('a[href]');
      if (!a || a.target || a.hasAttribute('download')) return;
      const url = new URL(a.href);
      if (url.origin !== location.origin || !INTERNAL.test(url.pathname)) return;
      e.preventDefault();
      go(url.pathname + url.search + url.hash);
    };
    document.addEventListener('click', onClick);
    return () => {
      removeEventListener('popstate', sync);
      removeEventListener('hashchange', sync);
      document.removeEventListener('click', onClick);
    };
  }, [go]);

  useEffect(() => {
    if (route.section !== 'apps') return;
    const href = `/apps/#${route.app}/${route.part}`;
    if (location.pathname + location.search + location.hash !== href) history.replaceState(null, '', href);
    try {
      localStorage.setItem(LAST, JSON.stringify({ app: route.app, part: route.part }));
    } catch {
      // Sin almacenamiento no se recuerda la última vista.
    }
  }, [route]);

  return <Ctx.Provider value={{ route, go }}>{children}</Ctx.Provider>;
}

const still = matchMedia('(prefers-reduced-motion: reduce)');
const OUT = 130;

/**
 * El escenario: enseña `children(valor, id)` y, cuando cambia `id`, anima la salida de
 * lo de antes y la entrada de lo nuevo. `index` dice hacia qué lado va.
 */
export function Scene({ id, index = 0, value, children, shift = 32, onSwap, className = '' }) {
  const ref = useRef(null);
  const [shown, setShown] = useState({ id, index, value });
  const dir = useRef(0);

  useLayoutEffect(() => {
    if (id === shown.id) {
      if (value !== shown.value) setShown({ id, index, value });
      return undefined;
    }
    dir.current = Math.sign(index - shown.index) || 1;
    const next = () => {
      setShown({ id, index, value });
      onSwap?.();
    };
    if (still.matches || !ref.current?.animate) {
      next();
      return undefined;
    }
    const out = ref.current.animate(
      [{ opacity: 1, transform: 'none' }, { opacity: 0, transform: `translateX(${-dir.current * shift * 0.5}px)` }],
      { duration: OUT, easing: 'cubic-bezier(0.4, 0, 1, 1)', fill: 'forwards' },
    );
    const t = setTimeout(() => {
      next();
      out.cancel();
    }, OUT);
    return () => {
      clearTimeout(t);
      out.cancel();
    };
  }, [id, index, value, shown, shift, onSwap]);

  const first = useRef(true);
  useLayoutEffect(() => {
    if (still.matches || !ref.current?.animate) return;
    const from = first.current ? 'translateY(14px)' : `translateX(${dir.current * shift}px)`;
    first.current = false;
    ref.current.animate([{ opacity: 0, transform: from }, { opacity: 1, transform: 'none' }], { duration: 460, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' });
  }, [shown.id, shift]);

  return (
    <div ref={ref} className={className}>
      {children(shown.value, shown.id)}
    </div>
  );
}
