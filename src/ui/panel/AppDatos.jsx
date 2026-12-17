// Panel › Apps › Datos: lo que define a cada app (nombre, icono, color, paquete y
// direcciones) y la ventana para crear una nueva. Los gráficos y la ficha lo usan.
import { useEffect, useMemo, useRef, useState } from 'react';
import { ArrowUpFromLine, TrashBin } from '@gravity-ui/icons';
import { Button, Card, ColorArea, ColorField, ColorPicker, ColorSlider, ColorSwatch, ColorSwatchPicker, Description, Input, Label, TextField, parseColor, toast } from '@heroui/react';
import { ConfirmDialog, FormModal } from '../kit/fields.jsx';
import { shrinkImage, usePanel } from './datos.jsx';
import { AppIcon } from './piezas.jsx';
import { useRoute } from './rutas.jsx';

const COLORS = ['#00b8d4', '#1d4ed8', '#7c3aed', '#be185d', '#ef4444', '#f97316', '#eab308', '#22c55e', '#14b8a6', '#64748b'];
const FIELDS = ['name', 'full', 'kind', 'category', 'pkg', 'support', 'page', 'privacy', 'deletion', 'color'];
const pick = (app) => Object.fromEntries(FIELDS.map((k) => [k, app[k] || '']));

function Color({ value, onChange }) {
  const color = parseColor(value || COLORS[0]);
  const set = (c) => c && onChange(c.toString('hex').toLowerCase());
  return (
    <ColorPicker value={color} onChange={set}>
      <ColorPicker.Trigger className="pn-color">
        <ColorSwatch size="md" />
        <span className="flex flex-col items-start">
          <Label>Color</Label>
          <small className="text-muted">{value}</small>
        </span>
      </ColorPicker.Trigger>
      <ColorPicker.Popover className="flex w-60 flex-col gap-3">
        <ColorSwatchPicker aria-label="Colores" value={color} onChange={set} className="flex-wrap">
          {COLORS.map((c) => (
            <ColorSwatchPicker.Item key={c} color={c}>
              <ColorSwatchPicker.Swatch />
              <ColorSwatchPicker.Indicator />
            </ColorSwatchPicker.Item>
          ))}
        </ColorSwatchPicker>
        <ColorArea aria-label="Color" className="max-w-full" colorSpace="hsb" xChannel="saturation" yChannel="brightness">
          <ColorArea.Thumb />
        </ColorArea>
        <ColorSlider aria-label="Tono" channel="hue" colorSpace="hsb">
          <ColorSlider.Track>
            <ColorSlider.Thumb />
          </ColorSlider.Track>
        </ColorSlider>
        <ColorField aria-label="Código del color" value={color} onChange={set}>
          <ColorField.Group>
            <ColorField.Input />
          </ColorField.Group>
        </ColorField>
      </ColorPicker.Popover>
    </ColorPicker>
  );
}

/** El icono, con su botón para cambiarlo. Se recorta en cuadrado a 512 px. */
function Icono({ app, icon, onIcon }) {
  const input = useRef(null);
  const url = useMemo(() => (icon ? URL.createObjectURL(icon) : ''), [icon]);
  useEffect(() => () => url && URL.revokeObjectURL(url), [url]);
  const take = async (file) => {
    if (!file) return;
    try {
      onIcon(await shrinkImage(file, { side: 512, square: true, max: 1_000_000 }));
    } catch (err) {
      toast.danger(err.message);
    }
  };
  return (
    <div className="flex items-center gap-4">
      <AppIcon app={url ? { ...app, icon: url, iconFit: 'cover' } : app} size="xl" />
      <div className="flex flex-col items-start gap-1.5">
        <Button size="sm" variant="secondary" onPress={() => input.current.click()}>
          <ArrowUpFromLine />
          {app.icon || url ? 'Cambiar icono' : 'Subir icono'}
        </Button>
        <small className="text-muted">Cuadrado, de 512 px o más</small>
      </div>
      <input ref={input} type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={(e) => { take(e.target.files[0]); e.target.value = ''; }} />
    </div>
  );
}

export function AppDatos({ app }) {
  const { saveApp, removeApp } = usePanel();
  const { go } = useRoute();
  const [form, setForm] = useState(() => pick(app));
  const [icon, setIcon] = useState(null);
  const [busy, setBusy] = useState(false);
  const [asking, setAsking] = useState(false);
  const before = pick(app);
  const changed = FIELDS.filter((k) => form[k] !== before[k]);
  const field = (key, label, props = {}) => (
    <TextField value={form[key]} onChange={(v) => setForm((f) => ({ ...f, [key]: v }))} isRequired={key === 'name'}>
      <Label>{label}</Label>
      <Input placeholder={props.placeholder} />
      {props.hint && <Description>{props.hint}</Description>}
    </TextField>
  );
  return (
    <Card className="gap-6">
      <div className="flex flex-wrap items-center justify-between gap-5">
        <Icono app={{ ...app, color: form.color }} icon={icon} onIcon={setIcon} />
        <Color value={form.color} onChange={(color) => setForm((f) => ({ ...f, color }))} />
      </div>
      <div className="grid gap-x-4 gap-y-5 md:grid-cols-2">
        {field('name', 'Nombre', { hint: 'El corto: sale en el panel y en los gráficos.' })}
        {field('full', 'Nombre en Google Play', { placeholder: form.name, hint: 'Hasta 30 letras en la ficha.' })}
        {field('kind', 'Qué es, en una línea', { placeholder: 'Tu agenda, sin enredos' })}
        {field('category', 'Categoría', { placeholder: 'Productividad' })}
        {field('pkg', 'Paquete', { placeholder: 'com.schwarckdev.app' })}
        {field('support', 'Correo de soporte', { placeholder: 'soporte@schwarckdev.com' })}
        {field('page', 'Página pública', { placeholder: '/mi-app/ o https://…' })}
        {field('privacy', 'Política de privacidad', { placeholder: '/mi-app/privacidad/' })}
        {field('deletion', 'Borrar la cuenta', { hint: 'Google Play la pide si la app tiene cuentas.' })}
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {app.custom && (
          <Button variant="danger-soft" onPress={() => setAsking(true)}>
            <TrashBin />
            Quitar del panel
          </Button>
        )}
        <span className="flex-1" />
        {(changed.length > 0 || icon) && <Button variant="secondary" onPress={() => { setForm(before); setIcon(null); }}>Descartar</Button>}
        <Button
          isDisabled={!changed.length && !icon}
          isPending={busy}
          onPress={async () => {
            setBusy(true);
            const ok = await saveApp(app.id, Object.fromEntries(changed.map((k) => [k, form[k]])), icon);
            setBusy(false);
            if (ok) setIcon(null);
          }}
        >
          Guardar cambios
        </Button>
      </div>
      <ConfirmDialog
        open={asking}
        title={`Quitar ${app.name} del panel`}
        text="Se borran sus datos, su icono y las imágenes de su ficha. Los diseños guardados en este navegador se quedan."
        confirm="Quitar"
        onClose={() => setAsking(false)}
        onConfirm={async () => {
          go('/apps/#studio/play');
          await removeApp(app.id);
        }}
      />
    </Card>
  );
}

const slug = (text) => text.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 30);

export function NuevaApp({ onClose, onDone }) {
  const { apps, saveApp } = usePanel();
  const [name, setName] = useState('');
  const [color, setColor] = useState(COLORS[1]);
  const [icon, setIcon] = useState(null);
  return (
    <FormModal
      title="Nueva app"
      submit="Crear"
      onClose={onClose}
      onSubmit={async (data) => {
        let id = slug(name);
        if (id.length < 2) {
          toast.warning('Ponle un nombre con letras o números.');
          return false;
        }
        for (let n = 2; apps.some((a) => a.id === id); n++) id = `${slug(name).slice(0, 27)}-${n}`;
        const ok = await saveApp(id, { name, color, kind: data.kind || '', category: data.category || '', support: 'soporte@schwarckdev.com' }, icon, `${name} ya está en el panel`);
        if (ok) onDone(id);
        return ok;
      }}
    >
      <div className="flex flex-wrap items-center justify-between gap-4 sm:col-span-2">
        <Icono app={{ name, color }} icon={icon} onIcon={setIcon} />
        <Color value={color} onChange={setColor} />
      </div>
      <TextField className="sm:col-span-2" isRequired value={name} onChange={setName} maxLength={40} autoFocus>
        <Label>Nombre</Label>
        <Input placeholder="Mi app" />
      </TextField>
      <TextField className="sm:col-span-2" name="kind" maxLength={120}>
        <Label>Qué es, en una línea</Label>
        <Input placeholder="Tu agenda, sin enredos" />
        <Description>Con esto se escriben los primeros textos de sus gráficos.</Description>
      </TextField>
      <TextField className="sm:col-span-2" name="category" maxLength={40}>
        <Label>Categoría</Label>
        <Input placeholder="Productividad" />
      </TextField>
    </FormModal>
  );
}
