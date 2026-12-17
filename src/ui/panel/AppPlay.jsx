// Panel › Apps › Google Play: los pasos de la ficha con su estado, las pistas de
// prueba, las imágenes puestas en la ficha y los textos, listos para copiar.
import { useState } from 'react';
import { ArrowUpRightFromSquare, Check, Palette } from '@gravity-ui/icons';
import { Button, Card, Label, ListBox, Select } from '@heroui/react';
import { PLAY_STEPS, PLAY_TODO, PLAY_TRACKS, STATES, playDone, playOf } from '../../apps-data.js';
import { EnFicha } from '../graficos/EnFicha.jsx';
import { Panel } from '../kit/parts.jsx';
import { Avance, Copiar } from './piezas.jsx';
import { usePanel } from './datos.jsx';
import { useRoute } from './rutas.jsx';

const NOTES = {
  studio: {
    textos: 'Abajo, listos para copiar',
    icono: 'public/cliente/icon-512.png',
    privacidad: 'schwarckdev.com/portal/privacidad/',
    acceso: 'El revisor entra en el modo Demo, sin cuenta',
    capturas: 'Se hacen y se ponen desde Gráficos',
  },
};

/** Cómo se hace cada paso, para «Lo siguiente». */
const HOW = {
  textos: 'En Play Console, Presencia en la tienda › Ficha principal. Nombre de 30 letras, descripción breve de 80 y completa de 4000.',
  icono: 'Un PNG de 512 × 512 sin esquinas redondeadas: Google las pone.',
  privacidad: 'Una página pública que diga qué datos guardas y cómo borrar la cuenta. Su dirección va en Datos.',
  acceso: 'En Contenido de la app › Acceso a la app, explica cómo entrar sin cuenta o da una de prueba.',
  capturas: 'En Gráficos, con «Hacer la serie completa» y «Usar en la ficha».',
  grafico: 'En Gráficos, elige «Gráfico de funciones» y después «Usar en la ficha».',
  contenido: 'En Contenido de la app: cuestionario de clasificación, seguridad de los datos, público y anuncios.',
  interna: 'En Pruebas › Prueba interna, crea una versión con el .aab y añade los correos de quienes prueban.',
  cerrada: 'Google pide 12 personas probando durante 14 días seguidos antes de dejarte publicar.',
  produccion: 'Al acabar la prueba cerrada, solicita el acceso a producción y crea la versión.',
};

/** El estado de un paso: todos los selectores miden lo mismo y quedan en columna. */
function Estado({ label, value, onChange }) {
  return (
    <Select className="pn-state" data-state={value} selectedKey={value} onSelectionChange={(k) => k && onChange(String(k))} aria-label={label}>
      <Select.Trigger>
        <Select.Value />
        <Select.Indicator />
      </Select.Trigger>
      <Select.Popover placement="bottom end">
        <ListBox>
          {STATES.map(([id, text]) => (
            <ListBox.Item key={id} id={id} textValue={text}>
              {text}
              <ListBox.ItemIndicator />
            </ListBox.Item>
          ))}
        </ListBox>
      </Select.Popover>
    </Select>
  );
}

function Paso({ app, step, play, onChange }) {
  const state = play[step.id];
  return (
    <li className="pn-step">
      <span className="pn-mark" data-state={state}>{state === 'done' && <Check />}</span>
      <div className="min-w-0 flex-1">
        <b>{step.what}</b>
        <small>{NOTES[app.id]?.[step.id] || step.note}</small>
      </div>
      <Estado label={`Estado de ${step.what}`} value={state} onChange={(v) => onChange(step.id, v)} />
    </li>
  );
}

function Textos({ app }) {
  const [open, setOpen] = useState(false);
  return (
    <Panel title="Textos de la ficha" description="Con el tope de letras que pone Google Play">
      <div className="grid gap-3 md:grid-cols-2">
        {app.texts.map(([label, max, text]) => {
          const long = text.length > 260;
          return (
            <div key={label} className={`pn-text ${long ? 'md:col-span-2' : ''}`}>
              <div className="flex items-center justify-between gap-2">
                <Label>{label}</Label>
                <span className="flex items-center gap-2">
                  <span className="text-xs tabular-nums text-muted">{text.length} de {max}</span>
                  <Copiar text={text} />
                </span>
              </div>
              <p className={`whitespace-pre-line text-sm ${long && !open ? 'line-clamp-5' : ''}`}>{text}</p>
              {long && <Button size="sm" variant="ghost" className="self-start" onPress={() => setOpen(!open)}>{open ? 'Ver menos' : 'Ver entero'}</Button>}
            </div>
          );
        })}
      </div>
    </Panel>
  );
}

export function AppPlay({ app }) {
  const { play: saved, savePlay } = usePanel();
  const { go } = useRoute();
  const play = playOf(app.id, saved[app.id]);
  const done = playDone(play);
  const next = [...PLAY_STEPS, ...PLAY_TRACKS].find((s) => play[s.id] !== 'done');
  const change = (id, value) => savePlay(app.id, { ...play, [id]: value });
  return (
    <div className="flex flex-col gap-4">
      <div className="pn-pair pn-pair--wide">
        <Card className="h-full gap-4">
          <div className="flex items-center justify-between gap-3">
            <Card.Title>Ficha de Google Play</Card.Title>
            <span className="text-sm tabular-nums text-muted">{done} de {PLAY_STEPS.length} listos</span>
          </div>
          <Avance done={done} total={PLAY_STEPS.length} label="Pasos listos" />
          <ul className="flex flex-col">{PLAY_STEPS.map((s) => <Paso key={s.id} app={app} step={s} play={play} onChange={change} />)}</ul>
        </Card>
        <Card className="h-full gap-4">
          <Card.Title>Publicación</Card.Title>
          <ul className="flex flex-col">{PLAY_TRACKS.map((s) => <Paso key={s.id} app={app} step={s} play={play} onChange={change} />)}</ul>
          <div className="flex flex-1 flex-col gap-1.5 rounded-2xl bg-surface-secondary p-4">
            <p className="sw-eyebrow">{next ? 'Lo siguiente' : 'Publicada'}</p>
            <b className="font-semibold">{next ? PLAY_TODO[next.id] : 'No queda nada por hacer'}</b>
            <p className="text-sm text-muted">{next ? HOW[next.id] : 'La app está en Google Play con todos los pasos listos.'}</p>
          </div>
          <div className="flex flex-col gap-3">
            <p className="text-sm text-muted">A Google Play se sube el .aab de la edición play, nunca el APK directo.</p>
            <Button variant="secondary" fullWidth onPress={() => open('https://play.google.com/console', '_blank', 'noopener')}>
              <ArrowUpRightFromSquare />
              Abrir Play Console
            </Button>
          </div>
        </Card>
      </div>

      <section className="flex flex-col gap-3">
        <div className="flex items-center justify-between gap-3">
          <h2 className="text-lg font-semibold">Imágenes de la ficha</h2>
          <Button size="sm" variant="secondary" onPress={() => go(`/apps/#${app.id}/graficos`)}>
            <Palette />
            Hacer gráficos
          </Button>
        </div>
        <EnFicha app={app} hint="Hazlas en Gráficos y pulsa «Usar en la ficha»: quedan aquí para descargarlas." />
      </section>

      {app.texts && <Textos app={app} />}
    </div>
  );
}
