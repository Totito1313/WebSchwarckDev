// /cliente-nuevo/ en pausa: quien tenía instalada la versión web deja de usarla.
// Se da de baja su service worker (solo el de esta dirección) y se aplica el tema.
import { initTheme } from './theme.js';

initTheme();
navigator.serviceWorker?.getRegistrations().then((regs) => {
  for (const r of regs) if (r.scope.endsWith('/cliente-nuevo/')) r.unregister();
}).catch(() => {});
