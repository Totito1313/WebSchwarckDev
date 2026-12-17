// Panel › Apps › Versiones y APK: la versión que la app ofrece a quien la instaló
// por APK. A la derecha se ve el aviso tal como sale en el teléfono.
import { useState } from 'react';
import { ArrowDownToLine, ArrowUpRightFromSquare } from '@gravity-ui/icons';
import { Button, Card, Description, Input, Label, TextArea, TextField } from '@heroui/react';
import { AmountField, DateInput } from '../kit/fields.jsx';
import { SwitchField } from '../kit/SwitchField.jsx';
import { usePanel } from './datos.jsx';
import { AppIcon, fecha } from './piezas.jsx';

const mb = (bytes) => (Number(bytes) > 0 ? `${(Number(bytes) / 1048576).toLocaleString('es-VE', { maximumFractionDigits: 1 })} MB` : '');

export function AppApk() {
  const { apk, apps, saveApk } = usePanel();
  const [form, setForm] = useState(() => ({ ...apk, notes: (apk?.notes || []).join('\n') }));
  const [busy, setBusy] = useState(false);
  const app = apps.find((a) => a.id === 'studio');
  const set = (key) => (value) => setForm((f) => ({ ...f, [key]: value }));
  const notes = form.notes.split('\n').map((l) => l.trim()).filter(Boolean);
  const dirty = JSON.stringify({ ...form, notes }) !== JSON.stringify({ ...apk, notes: apk?.notes || [] });
  const behind = apk && form.versionName !== apk.versionName && Number(form.versionCode) <= Number(apk.versionCode);

  const publish = async () => {
    setBusy(true);
    await saveApk({ ...form, notes });
    setBusy(false);
  };
  return (
    <div className="pn-pair pn-pair--wide">
      <Card className="h-full gap-5">
        <Card.Header>
          <Card.Title>Versión publicada</Card.Title>
          <Card.Description>Al abrir la app, compara esta versión con la suya y ofrece descargarla.</Card.Description>
        </Card.Header>
        <div className="grid gap-4 sm:grid-cols-3">
          <TextField value={form.versionName} onChange={set('versionName')} isRequired>
            <Label>Versión</Label>
            <Input placeholder="1.2.0" />
          </TextField>
          <AmountField label="Código" value={form.versionCode} onChange={set('versionCode')} min={1} step={1} />
          <DateInput label="Fecha" value={form.releasedAt} onChange={set('releasedAt')} />
        </div>
        {behind && <p className="text-sm text-warning">El código tiene que subir en cada versión: ahora va por el {apk.versionCode}. Si no sube, la app no avisa.</p>}
        <TextField value={form.apkUrl} onChange={set('apkUrl')} type="url">
          <Label>Enlace directo al APK</Label>
          <Input placeholder="https://…/Schwarck-Portal-v1.2.0-direct.apk" />
          <Description>Pesa más de 25 MB, así que no cabe en la web: súbelo a Cloudflare R2 o a un release público y pega aquí el enlace.</Description>
        </TextField>
        <div className="grid gap-4 sm:grid-cols-2">
          <TextField value={form.sha256} onChange={set('sha256')}>
            <Label>Huella SHA-256</Label>
            <Input placeholder="64 caracteres" />
            <Description>La imprime el script de compilación. Con ella la app comprueba la descarga.</Description>
          </TextField>
          <AmountField label="Tamaño en bytes" value={form.sizeBytes} onChange={set('sizeBytes')} step={1} description={mb(form.sizeBytes) ? `Son ${mb(form.sizeBytes)}. Se ve antes de descargar.` : 'Se ve antes de descargar.'} />
        </div>
        <TextField value={form.notes} onChange={set('notes')}>
          <Label>Novedades, una por línea</Label>
          <TextArea rows={5} placeholder="Aprueba una pieza desde el aviso" />
        </TextField>
        <div className="grid gap-4 sm:grid-cols-2">
          <AmountField label="Código mínimo" value={form.minVersionCode} onChange={set('minVersionCode')} step={1} description="Quien tenga uno menor no puede saltarse la actualización." />
          <TextField value={form.playUrl} onChange={set('playUrl')} type="url">
            <Label>Ficha de Google Play</Label>
            <Input />
            <Description>La app instalada desde Google Play abre esta ficha.</Description>
          </TextField>
        </div>
        <SwitchField label="Obligatoria para todos" description="Nadie puede seguir con una versión anterior." isSelected={Boolean(form.required)} onChange={set('required')} />
        <div className="mt-auto flex flex-wrap justify-end gap-2">
          <Button variant="secondary" onPress={() => open('/api/portal-app/version', '_blank', 'noopener')}>
            <ArrowUpRightFromSquare />
            Ver lo que lee la app
          </Button>
          <Button isDisabled={!dirty} isPending={busy} onPress={publish}>Publicar versión</Button>
        </div>
      </Card>

      <Card className="pn-phonebox h-full">
        <p className="text-sm font-medium">Así sale en el teléfono</p>
        <div className="pn-notice">
          <div className="flex items-center gap-3">
            <AppIcon app={app} />
            <div className="min-w-0">
              <b className="block truncate">Nueva versión {form.versionName || '…'}</b>
              <small className="text-muted">{[mb(form.sizeBytes), fecha(form.releasedAt)].filter(Boolean).join(' · ') || 'Lista para instalar'}</small>
            </div>
          </div>
          {notes.length > 0 && <ul>{notes.slice(0, 6).map((n, i) => <li key={i}>{n}</li>)}</ul>}
          {notes.length > 6 && <small className="text-muted">Y {notes.length - 6} más</small>}
          <div className="flex flex-col gap-2">
            <span className="pn-notice__go"><ArrowDownToLine className="size-4" />Descargar e instalar</span>
            {!form.required && <span className="pn-notice__later">Más tarde</span>}
          </div>
        </div>
      </Card>
    </div>
  );
}
