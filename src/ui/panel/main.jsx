// Panel: una sola aplicación para Inicio, Apps, Negocio y Sitio web. Las cuatro
// páginas (/admin/, /apps/, /admin/negocio/ y /admin/sitio/) cargan este archivo y
// pasar de una a otra no recarga: ver rutas.jsx.
import { useCallback, useEffect } from 'react';
import { mount } from '../kit/mount.jsx';
import { Apps } from './Apps.jsx';
import { Barra } from './Barra.jsx';
import { PanelProvider, usePanel } from './datos.jsx';
import { Entrada } from './Entrada.jsx';
import { Inicio } from './Inicio.jsx';
import { Negocio } from './Negocio.jsx';
import { Router, SECTIONS, Scene, useRoute } from './rutas.jsx';
import { Sitio } from './Sitio.jsx';
import './panel.css';

const SCREENS = { inicio: Inicio, apps: Apps, negocio: Negocio, sitio: Sitio };

function Pantallas() {
  const { phase } = usePanel();
  const { route } = useRoute();
  const ready = phase === 'ready';
  useEffect(() => {
    document.title = `${SECTIONS.find((s) => s.id === route.section).label} | Panel Schwarck`;
  }, [route.section]);
  const toTop = useCallback(() => scrollTo(0, 0), []);
  const id = ready ? route.section : 'entrada';
  return (
    <>
      <Barra />
      <main className="pn-main">
        <Scene id={id} index={SECTIONS.findIndex((s) => s.id === route.section)} value={route} onSwap={toTop}>
          {(shown, at) => {
            const Screen = at === 'entrada' ? Entrada : SCREENS[shown.section];
            return <Screen route={shown} />;
          }}
        </Scene>
      </main>
    </>
  );
}

mount(
  <PanelProvider>
    <Router>
      <Pantallas />
    </Router>
  </PanelProvider>,
);
