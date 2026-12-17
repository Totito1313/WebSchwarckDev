// Carrusel de pantallas (CeroFiao y Schwarck Studio): flechas, barra de avance y arrastre con
// el ratón. Cada pantalla recibe --d (de −1 a 1) y --ad, su valor absoluto, para girar en 3D.
import { reducedMotion, setVar } from './motion.js';

export function initStrips() {
  for (const strip of document.querySelectorAll('[data-strip]')) {
    const track = strip.querySelector('[data-track]');
    const prev = strip.querySelector('[data-dir="-1"]');
    const next = strip.querySelector('[data-dir="1"]');
    const bar = strip.querySelector('.strip-bar i');
    const items = [...track.children];
    const smooth = reducedMotion ? 'auto' : 'smooth';
    const stepSize = () => items[0].getBoundingClientRect().width + parseFloat(getComputedStyle(track).columnGap || '24');

    // Carrusel en 3D: cada pantalla sabe a qué distancia está del centro (−1 a 1).
    const depth = () => {
      if (reducedMotion) return;
      const mid = track.scrollLeft + track.clientWidth / 2;
      const reach = Math.max(1, track.clientWidth / 2);
      for (const item of items) {
        const d = Math.max(-1, Math.min(1, (item.offsetLeft + item.offsetWidth / 2 - mid) / reach));
        setVar(item, '--d', d, 3);
        setVar(item, '--ad', Math.abs(d), 3);
      }
    };
    const sync = () => {
      depth();
      const max = track.scrollWidth - track.clientWidth;
      prev.disabled = track.scrollLeft <= 2;
      next.disabled = track.scrollLeft >= max - 2;
      if (bar) {
        const visible = Math.min(1, track.clientWidth / track.scrollWidth);
        const at = max > 0 ? track.scrollLeft / max : 0;
        bar.style.setProperty('--v', (visible + (1 - visible) * at).toFixed(3));
      }
    };
    track.addEventListener('scroll', sync, { passive: true });
    addEventListener('resize', sync);
    addEventListener('load', sync);
    sync();

    for (const btn of [prev, next]) {
      btn.addEventListener('click', () => track.scrollBy({ left: stepSize() * Number(btn.dataset.dir), behavior: smooth }));
    }

    // Arrastrar con el ratón; con el dedo ya lo hace el navegador.
    let down = false;
    let dragged = false;
    let startX = 0;
    let startLeft = 0;
    let settle = 0;
    track.addEventListener('pointerdown', (e) => {
      if (e.pointerType !== 'mouse' || e.button !== 0) return;
      down = true;
      dragged = false;
      startX = e.clientX;
      startLeft = track.scrollLeft;
      clearTimeout(settle);
    });
    addEventListener('pointermove', (e) => {
      if (!down) return;
      const dx = e.clientX - startX;
      if (!dragged && Math.abs(dx) > 5) { dragged = true; track.classList.add('is-drag'); }
      if (dragged) track.scrollLeft = startLeft - dx;
    });
    const release = () => {
      if (!down) return;
      down = false;
      if (!dragged) return;
      // Termina en la pantalla más cercana antes de devolverle el imán al carril.
      const mid = track.scrollLeft + track.clientWidth / 2;
      let best = items[0];
      for (const item of items) {
        const c = item.offsetLeft + item.offsetWidth / 2;
        if (Math.abs(c - mid) < Math.abs(best.offsetLeft + best.offsetWidth / 2 - mid)) best = item;
      }
      const target = best.offsetLeft + best.offsetWidth / 2 - track.clientWidth / 2;
      track.scrollTo({ left: target, behavior: smooth });
      settle = setTimeout(() => track.classList.remove('is-drag'), 500);
    };
    addEventListener('pointerup', release);
    addEventListener('pointercancel', release);
    track.addEventListener('dragstart', (e) => e.preventDefault());
  }
}
