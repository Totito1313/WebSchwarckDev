// Panel › Apps › Página pública: la página tal como se ve, sus direcciones y, en
// CeroFiao, qué dicen los botones de descarga.
import { useState } from 'react';
import { ArrowUpRightFromSquare, Globe } from '@gravity-ui/icons';
import { Button, Card, Chip, Description, Input, Label, TextField } from '@heroui/react';
import { DOWNLOAD_TEXTS, resolveDownload } from '../../cf-download.js';
import { Empty, Panel } from '../kit/parts.jsx';
import { usePanel } from './datos.jsx';
import { Copiar, Opcion } from './piezas.jsx';
import { useRoute } from './rutas.jsx';
import { Vista } from './Vista.jsx';

const full = (path) => (path?.startsWith('/') ? `https://schwarckdev.com${path}` : path);

const WHERE = {
  cerofiao: 'Las novedades y las reseñas que publicas aquí salen en la página. El botón de descarga se decide más abajo.',
  studio: 'El botón de descarga, la huella del APK y las novedades salen de Versiones y APK: al publicar una versión, la página cambia sola.',
  lion: 'Es una presentación mientras la app está en desarrollo.',
};

const MODES = [
  ['soon', 'Próximamente', 'Todavía no se instala. Los botones bajan a la sección de descarga y el del cierre pide acceso a la prueba.'],
  ['test', 'Prueba abierta', 'Cualquiera puede unirse: todos los botones llevan al enlace de la prueba.'],
  ['play', 'En Google Play', 'Publicada: todos los botones llevan a su ficha.'],
];

function BotonDescarga() {
  const { download, saveDownload } = usePanel();
  const [form, setForm] = useState(download);
  const [busy, setBusy] = useState(false);
  const set = (k) => (v) => setForm((f) => ({ ...f, [k]: v }));
  const dirty = JSON.stringify(form) !== JSON.stringify(download);
  const { note, buttons } = resolveDownload(form);
  const where = (href) => (href ? href.replace(/^mailto:([^?]+).*/, 'Correo a $1').replace(/^https:\/\//, '') : 'Baja a la sección de descarga');
  const hint = DOWNLOAD_TEXTS[form.mode];
  return (
    <div className="pn-pair pn-pair--wide">
      <Card className="h-full gap-5">
        <Card.Header>
          <Card.Title>Botón de descarga</Card.Title>
          <Card.Description>El de arriba, el de la barra y el del cierre. Se ve en un minuto.</Card.Description>
        </Card.Header>
        <div className="grid gap-2 sm:grid-cols-3" role="radiogroup" aria-label="En qué punto está la app">
          {MODES.map(([id, label, text]) => <Opcion key={id} on={form.mode === id} onSelect={() => set('mode')(id)} title={label} text={text} />)}
        </div>
        <div className="grid gap-4 sm:grid-cols-2">
          <TextField value={form.playUrl || ''} onChange={set('playUrl')} type="url">
            <Label>Enlace de Google Play</Label>
            <Input placeholder="https://play.google.com/store/apps/details?id=…" />
            <Description>{form.mode === 'play' ? 'Hace falta en este estado.' : 'Déjalo listo para cuando se publique.'}</Description>
          </TextField>
          <TextField value={form.testUrl || ''} onChange={set('testUrl')}>
            <Label>Enlace de la prueba</Label>
            <Input placeholder="https://… o mailto:…" />
            <Description>{form.mode === 'test' ? 'Hace falta en este estado.' : 'Sin él, el botón del cierre abre un correo.'}</Description>
          </TextField>
          <TextField value={form.hero || ''} onChange={set('hero')} maxLength={48}>
            <Label>Botón principal</Label>
            <Input placeholder={hint.hero} />
          </TextField>
          <TextField value={form.bar || ''} onChange={set('bar')} maxLength={24}>
            <Label>Botón de la barra</Label>
            <Input placeholder={hint.bar} />
          </TextField>
          <TextField value={form.final || ''} onChange={set('final')} maxLength={48}>
            <Label>Botón del cierre</Label>
            <Input placeholder={hint.final} />
          </TextField>
          <TextField value={form.note || ''} onChange={set('note')} maxLength={160}>
            <Label>Nota del cierre</Label>
            <Input placeholder={hint.note} />
          </TextField>
        </div>
        <div className="mt-auto flex justify-end gap-2">
          {dirty && <Button variant="secondary" onPress={() => setForm(download)}>Descartar</Button>}
          <Button isDisabled={!dirty} isPending={busy} onPress={async () => { setBusy(true); await saveDownload(form); setBusy(false); }}>Guardar cambios</Button>
        </div>
      </Card>
      <Card className="pn-phonebox h-full">
        <p className="text-sm font-medium">Así se ve</p>
        <div className="flex w-full flex-col gap-4">
          {[['hero', 'Arriba'], ['bar', 'En la barra'], ['final', 'En el cierre']].map(([role, label]) => (
            <div key={role} className="flex flex-col items-center gap-1.5 text-center">
              <small className="text-muted">{label}</small>
              <span className="pn-pill" data-solid={role !== 'bar' || undefined}>{buttons[role].label}</span>
              <small className="max-w-full truncate text-muted">{where(buttons[role].href)}</small>
            </div>
          ))}
          <p className="text-center text-sm text-muted">{note}</p>
        </div>
      </Card>
    </div>
  );
}

export function AppPagina({ app }) {
  const { go } = useRoute();
  if (!app.page) {
    return <Empty icon={Globe} title="Todavía no tiene página" text="Cuando exista, pon su dirección en Datos y la verás aquí." action={<Button size="sm" onPress={() => go(`/apps/#${app.id}/datos`)}>Ir a Datos</Button>} />;
  }
  const url = full(app.page);
  const ours = app.page.startsWith('/');
  const rows = [['Página', app.page], ['Privacidad', app.privacy], ['Borrar la cuenta', app.deletion]];
  return (
    <div className="flex flex-col gap-4">
      <div className="pn-pair pn-pair--wide">
        {ours ? <Vista src={app.page} title={`Página de ${app.name}`} height={460} /> : <Empty icon={Globe} title="Está en otro sitio" text={url.replace('https://', '')} />}
        <Panel title="Direcciones" description="Google Play pide la de privacidad y la de borrar la cuenta" className="pn-fill h-full">
          <ul className="flex flex-col gap-4">
            {rows.map(([label, path]) => (
              <li key={label} className="flex items-center justify-between gap-3">
                <span className="min-w-0">
                  <b className="block text-sm font-medium">{label}</b>
                  <small className="block truncate text-muted">{path ? full(path).replace('https://', '') : 'Sin poner'}</small>
                </span>
                {path ? <Copiar text={full(path)} /> : <Chip size="sm" variant="soft" color="warning">Falta</Chip>}
              </li>
            ))}
          </ul>
          <div className="my-5 flex flex-1 flex-col gap-1.5 rounded-2xl bg-surface-secondary p-4">
            <p className="sw-eyebrow">De dónde sale</p>
            <p className="text-sm">{WHERE[app.id] || 'De los archivos de su carpeta en el sitio. Las direcciones se cambian en Datos.'}</p>
          </div>
          <Button variant="secondary" fullWidth onPress={() => open(url, '_blank', 'noopener')}>
            <ArrowUpRightFromSquare />
            Abrir la página
          </Button>
        </Panel>
      </div>
      {app.id === 'cerofiao' && <BotonDescarga />}
    </div>
  );
}
