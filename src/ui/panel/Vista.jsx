// Panel: una página del sitio en vivo, encogida para caber en una tarjeta. Se puede
// bajar y tocar dentro, y cambiar entre verla como en el ordenador o en el teléfono.
import { useLayoutEffect, useRef, useState } from 'react';
import { Display, Smartphone } from '@gravity-ui/icons';
import { Spinner, ToggleButton, ToggleButtonGroup, useTheme } from '@heroui/react';

const WIDTH = { desktop: 1180, phone: 390 };

/** height: alto de la ventana en la tarjeta. themed: la página acepta ?tema=dark|light. */
export function Vista({ src, title, height = 460, themed = false, start = 'desktop', bar }) {
  const box = useRef(null);
  const [device, setDevice] = useState(start);
  const [w, setW] = useState(0);
  const [ready, setReady] = useState('');
  const { resolvedTheme } = useTheme('system');
  useLayoutEffect(() => {
    const ro = new ResizeObserver(([e]) => setW(e.contentRect.width));
    ro.observe(box.current);
    return () => ro.disconnect();
  }, []);
  const real = WIDTH[device];
  const scale = w ? Math.min(1, device === 'phone' ? Math.min(w / real, 0.86) : w / real) : 0;
  const dark = (resolvedTheme || document.documentElement.getAttribute('data-theme')) === 'dark';
  const [path, hash] = src.split('#');
  const url = `${path}${themed ? `?tema=${dark ? 'dark' : 'light'}` : ''}${hash ? `#${hash}` : ''}`;
  const key = `${url} ${device}`;
  return (
    <div className="pn-view">
      <div className="pn-view__bar">
        {bar || <span className="truncate text-sm text-muted">schwarckdev.com{path}</span>}
        <ToggleButtonGroup aria-label="Cómo verla" size="sm" selectionMode="single" disallowEmptySelection selectedKeys={new Set([device])} onSelectionChange={(k) => setDevice([...k][0])}>
          <ToggleButton id="desktop" isIconOnly aria-label="En el ordenador"><Display /></ToggleButton>
          <ToggleButton id="phone" isIconOnly aria-label="En el teléfono">
            <ToggleButtonGroup.Separator />
            <Smartphone />
          </ToggleButton>
        </ToggleButtonGroup>
      </div>
      <div ref={box} className="pn-view__box" data-device={device} style={{ height }}>
        {ready !== key && <Spinner className="pn-view__wait" />}
        {scale > 0 && (
          <div className="pn-view__clip" style={{ width: real * scale, height }}>
            <iframe key={key} src={url} title={title} data-ready={ready === key || undefined} onLoad={() => setReady(key)} style={{ width: real, height: height / scale, transform: `scale(${scale})` }} />
          </div>
        )}
      </div>
    </div>
  );
}
