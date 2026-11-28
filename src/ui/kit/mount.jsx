// Arranque común de las páginas hechas con HeroUI: estilos, idioma y avisos.
// HeroUI v3 no necesita Provider; lo que sí hace falta una vez por página es el
// idioma de las fechas y números (I18nProvider) y la zona de los avisos (Toast).
import { StrictMode, useEffect } from 'react';
import { createRoot } from 'react-dom/client';
import { I18nProvider, Toast } from '@heroui/react';
import '../app.css';

/** Mantiene la barra de estado del teléfono sincronizada con el tema claro u oscuro. */
function ThemeMetaSync() {
  useEffect(() => {
    const sync = () => {
      const dark = document.documentElement.getAttribute('data-theme') === 'dark' || document.documentElement.classList.contains('dark');
      const color = dark ? '#000000' : '#f1f2f3';
      let meta = document.querySelector('meta[name="theme-color"]:not([media])');
      if (!meta) {
        document.querySelectorAll('meta[name="theme-color"]').forEach((m) => m.remove());
        meta = document.createElement('meta');
        meta.name = 'theme-color';
        document.head.append(meta);
      }
      meta.content = color;
    };
    sync();
    const mo = new MutationObserver(sync);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'class'] });
    return () => mo.disconnect();
  }, []);
  return null;
}

export function mount(app, { toasts = 'bottom end' } = {}) {
  createRoot(document.getElementById('root')).render(
    <StrictMode>
      <I18nProvider locale="es-VE">
        <ThemeMetaSync />
        {app}
        <Toast.Provider placement={toasts} />
      </I18nProvider>
    </StrictMode>,
  );
}
