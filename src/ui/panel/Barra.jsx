// Panel: la barra flotante de arriba y, en el teléfono, las secciones abajo.
// La píldora de la sección activa se desliza de una a otra (kit/Segment.jsx).
import { useEffect, useState } from 'react';
import { ArrowRightFromSquare, ArrowUpRightFromSquare, Moon, Sun } from '@gravity-ui/icons';
import { Button, Tooltip, useTheme } from '@heroui/react';
import { Segment } from '../kit/Segment.jsx';
import { usePanel } from './datos.jsx';
import { SECTIONS, useRoute } from './rutas.jsx';

function ThemeButton() {
  const { resolvedTheme, setTheme } = useTheme('system');
  const dark = (resolvedTheme || document.documentElement.getAttribute('data-theme')) === 'dark';
  return (
    <Tooltip delay={400}>
      <Button isIconOnly variant="ghost" size="sm" aria-label={dark ? 'Pasar a claro' : 'Pasar a oscuro'} onPress={() => setTheme(dark ? 'light' : 'dark')}>
        <span className="pn-theme" data-dark={dark}>
          <Sun />
          <Moon />
        </span>
      </Button>
      <Tooltip.Content>{dark ? 'Claro' : 'Oscuro'}</Tooltip.Content>
    </Tooltip>
  );
}

export function Barra() {
  const { route } = useRoute();
  const { phase, logout } = usePanel();
  const [lifted, setLifted] = useState(false);
  useEffect(() => {
    const on = () => setLifted(scrollY > 12);
    on();
    addEventListener('scroll', on, { passive: true });
    return () => removeEventListener('scroll', on);
  }, []);

  return (
    <>
      <header className="pn-bar sw-glass" data-lifted={lifted}>
        <a href="/admin/" className="pn-brand" aria-label="Panel, ir al inicio">
          <img src="/favicon.svg" alt="" width="34" height="34" />
          <span>Panel</span>
        </a>
        <Segment variant="bare" scroll={false} label="Secciones del panel" items={SECTIONS} value={route.section} />
        <div className="flex items-center gap-1">
          <Tooltip delay={400}>
            <Button isIconOnly variant="ghost" size="sm" aria-label="Ver el sitio" onPress={() => open('/', '_blank', 'noopener')}>
              <ArrowUpRightFromSquare />
            </Button>
            <Tooltip.Content>Ver el sitio</Tooltip.Content>
          </Tooltip>
          <ThemeButton />
          {phase === 'ready' && (
            <Tooltip delay={400}>
              <Button isIconOnly variant="ghost" size="sm" aria-label="Salir" onPress={logout}>
                <ArrowRightFromSquare />
              </Button>
              <Tooltip.Content>Salir</Tooltip.Content>
            </Tooltip>
          )}
        </div>
      </header>
      <div className="pn-dock sw-glass">
        <Segment variant="bare" scroll={false} label="Secciones del panel" items={SECTIONS} value={route.section} />
      </div>
    </>
  );
}
