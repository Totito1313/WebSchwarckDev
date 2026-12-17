// Panel: piezas pequeñas que usan varias secciones.
import { useState } from 'react';
import { Check, ChevronRight, Copy, Picture } from '@gravity-ui/icons';
import { Button, ProgressBar, toast } from '@heroui/react';

const SIZES = { sm: 36, md: 48, lg: 64, xl: 80 };
/** El icono de verdad de una app. Los que son un dibujo suelto llevan fondo y aire. */
export function AppIcon({ app, size = 'md' }) {
  const px = SIZES[size];
  if (!app.icon) {
    return <span className="pn-ico grid place-items-center font-semibold text-white" style={{ width: px, height: px, background: app.color, fontSize: px * 0.42 }} aria-hidden="true">{app.name?.[0]?.toUpperCase() || <Picture className="size-1/3" />}</span>;
  }
  return <img className="pn-ico" data-fit={app.iconFit} src={app.icon} alt="" width={px} height={px} style={{ width: px, height: px, padding: app.iconFit === 'contain' ? px * 0.09 : 0 }} />;
}

/** Avance de la ficha: «6 de 7», con su barra. */
export function Avance({ done, total, label }) {
  return (
    <ProgressBar value={done} maxValue={total} size="sm" color={done === total ? 'success' : 'accent'} aria-label={label}>
      <ProgressBar.Track>
        <ProgressBar.Fill />
      </ProgressBar.Track>
    </ProgressBar>
  );
}

/** Fila que lleva a otro sitio: icono, dos líneas y la flecha al final. */
export function Fila({ href, media, title, note, end, external }) {
  return (
    <a href={href} className="pn-row" {...(external ? { target: '_blank', rel: 'noopener' } : {})}>
      {media}
      <span className="min-w-0 flex-1">
        <b>{title}</b>
        {note && <small>{note}</small>}
      </span>
      {end}
      <ChevronRight className="size-4 shrink-0 text-muted" aria-hidden />
    </a>
  );
}

export function Copiar({ text, label = 'Copiar', done = 'Copiado', size = 'sm', variant = 'secondary' }) {
  const [ok, setOk] = useState(false);
  return (
    <Button
      size={size}
      variant={variant}
      onPress={async () => {
        try {
          await navigator.clipboard.writeText(text);
          setOk(true);
          setTimeout(() => setOk(false), 1600);
        } catch {
          toast.danger('El navegador no dejó copiar. Selecciónalo a mano.');
        }
      }}
    >
      {ok ? <Check /> : <Copy />}
      {ok ? done : label}
    </Button>
  );
}

export const fecha = (iso, opts = { day: 'numeric', month: 'short', year: 'numeric' }) => {
  if (!iso) return '';
  const d = new Date(/^\d{4}-\d{2}-\d{2}$/.test(iso) ? `${iso}T12:00:00` : iso);
  return Number.isNaN(d.getTime()) ? '' : new Intl.DateTimeFormat('es-VE', opts).format(d);
};
export const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

/** Una opción con su explicación. Va dentro de un grupo con role="radiogroup". */
export function Opcion({ on, onSelect, title, text }) {
  return (
    <button type="button" role="radio" aria-checked={on} className="pn-option" data-on={on || undefined} onClick={onSelect}>
      <b>{title}</b>
      <small>{text}</small>
    </button>
  );
}
