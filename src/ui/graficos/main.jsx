// Estudio de gráficos (/apps/tienda/?app=…): la galería de diseños y el editor.
import { useCallback, useEffect, useState } from 'react';
import { ArrowLeft } from '@gravity-ui/icons';
import { Spinner } from '@heroui/react';
import { mount } from '../kit/mount.jsx';
import { ThemeSwitch } from '../kit/ThemeSwitch.jsx';
import { getDesign } from './almacen.js';
import { Editor } from './Estudio.jsx';
import { loadApps } from './ficha.js';
import { Galeria } from './Galeria.jsx';
import { loadFonts } from './motor.js';
import './graficos.css';

const params = () => {
  const q = new URLSearchParams(location.search);
  return { app: q.get('app') || 'studio', d: q.get('d') };
};

function Pagina() {
  const [data, setData] = useState(null);
  const [at, setAt] = useState(params);
  const [design, setDesign] = useState(null);

  // Las plantillas miden los textos: sin sus letras cargadas saldrían descolocadas.
  useEffect(() => void Promise.all([loadApps(), loadFonts(['inter', 'anton', 'fraunces', 'caveat'])]).then(([x]) => setData(x)), []);
  useEffect(() => {
    const on = () => setAt(params());
    addEventListener('popstate', on);
    return () => removeEventListener('popstate', on);
  }, []);
  useEffect(() => {
    if (!at.d) setDesign(null);
    else if (design?.id !== at.d) getDesign(at.d).then((d) => (d ? setDesign(d) : go({ d: null })), () => go({ d: null }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [at.d]);

  const go = useCallback((next, replace) => {
    const to = { ...params(), ...next };
    const q = new URLSearchParams({ app: to.app, ...(to.d ? { d: to.d } : {}) });
    history[replace ? 'replaceState' : 'pushState'](null, '', `?${q}`);
    setAt(to);
  }, []);

  if (!data || (at.d && !design)) {
    return (
      <div className="grid min-h-dvh place-items-center">
        <Spinner size="lg" />
      </div>
    );
  }
  if (at.d && design) return <Editor design={design} apps={data.apps} authed={data.authed} onExit={() => go({ d: null })} />;

  const app = data.apps.find((a) => a.id === at.app) || data.apps[0];
  return (
    <main className="gr-home">
      <header className="gr-home__top">
        <a href={`/apps/#${app.id}/graficos`} className="gr-back"><ArrowLeft />Apps</a>
        <span className="flex-1" />
        <ThemeSwitch />
      </header>
      <div className="flex flex-col gap-2">
        <h1 className="text-3xl font-semibold tracking-tight sm:text-4xl">Gráficos</h1>
        <p className="max-w-2xl text-sm text-muted">Capturas y gráfico de funciones para Google Play, publicaciones e historias para Instagram. Cada pieza se mueve, se gira y se reescribe, y se descarga tal como la ves.</p>
      </div>
      <nav className="gr-apps" aria-label="App">
        {data.apps.map((a) => (
          <button key={a.id} type="button" data-on={a.id === app.id || undefined} aria-pressed={a.id === app.id} onClick={() => go({ app: a.id }, true)}>
            <img src={a.icon} alt="" width="36" height="36" data-fit={a.iconFit} />
            {a.name}
          </button>
        ))}
      </nav>
      <Galeria key={app.id} app={app} apps={data.apps} authed={data.authed} onOpen={(d) => { setDesign(d); go({ d: d.id, app: d.app }); }} />
    </main>
  );
}

mount(<Pagina />);
