// Panel › Apps › Novedades: en CeroFiao, la lista que sale en su página; en Schwarck
// Studio, las de la versión del APK (se escriben al publicarla).
import { useState } from 'react';
import { ArrowDown, ArrowUp, ArrowUpRightFromSquare, Ellipsis, Eye, EyeSlash, LogoAndroid, Megaphone, Pencil, Plus, TrashBin } from '@gravity-ui/icons';
import { Button, Card, Chip, Description, Dropdown, Input, Label, TextArea, TextField, toast } from '@heroui/react';
import { ConfirmDialog, DateInput, FormModal } from '../kit/fields.jsx';
import { SwitchField } from '../kit/SwitchField.jsx';
import { Empty } from '../kit/parts.jsx';
import { usePanel } from './datos.jsx';
import { fecha, plural } from './piezas.jsx';
import { useRoute } from './rutas.jsx';

const today = () => new Date().toLocaleDateString('en-CA');

function Version({ entry, isNew, onClose, onSave }) {
  const [form, setForm] = useState({ ...entry, items: entry.items.join('\n') });
  const set = (k) => (v) => setForm((f) => ({ ...f, [k]: v }));
  return (
    <FormModal
      title={isNew ? 'Nueva versión' : 'Editar versión'}
      onClose={onClose}
      submit={form.published ? 'Guardar y publicar' : 'Guardar borrador'}
      onSubmit={async () => {
        const items = form.items.split('\n').map((l) => l.trim()).filter(Boolean);
        if (!items.length) {
          toast.warning('Escribe al menos un cambio.');
          return false;
        }
        return onSave({ ...form, items });
      }}
    >
      <TextField className="sm:col-span-2" isRequired value={form.title} onChange={set('title')} maxLength={80} autoFocus>
        <Label>Título</Label>
        <Input placeholder="Versión 1.2" />
      </TextField>
      <DateInput label="Fecha" value={form.date} onChange={set('date')} />
      <TextField value={form.tag} onChange={set('tag')} maxLength={40}>
        <Label>Etiqueta</Label>
        <Input placeholder="En prueba interna" />
      </TextField>
      <TextField className="sm:col-span-2" isRequired value={form.items} onChange={set('items')}>
        <Label>Cambios, uno por línea</Label>
        <TextArea rows={8} placeholder="Escanea la factura sin conexión" />
        <Description>Así se leen en la página, con un punto cada uno.</Description>
      </TextField>
      <SwitchField className="sm:col-span-2" label="Publicada" description="Apagado, se queda como borrador y no sale en la página." isSelected={form.published} onChange={set('published')} />
    </FormModal>
  );
}

export function NovedadesCeroFiao() {
  const { entries, saveEntries } = usePanel();
  const [edit, setEdit] = useState(null);
  const [drop, setDrop] = useState(null);
  const move = (i, by) => {
    const next = [...entries];
    next.splice(i + by, 0, next.splice(i, 1)[0]);
    saveEntries(next, 'Orden guardado');
  };
  const act = (entry, i) => (key) => {
    if (key === 'edit') setEdit({ entry, i });
    else if (key === 'up') move(i, -1);
    else if (key === 'down') move(i, 1);
    else if (key === 'toggle') saveEntries(entries.map((e) => (e === entry ? { ...e, published: e.published === false } : e)), entry.published === false ? 'Publicada en la página' : 'Guardada como borrador');
    else setDrop(entry);
  };
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm text-muted">La primera sale abierta en la página. Los cambios tardan hasta dos minutos en verse.</p>
        <div className="flex gap-2">
          <Button size="sm" variant="secondary" onPress={() => open('/cerofiao/#novedades', '_blank', 'noopener')}>
            <ArrowUpRightFromSquare />
            Ver en la página
          </Button>
          <Button size="sm" onPress={() => setEdit({ i: -1, entry: { id: '', title: '', date: today(), tag: '', published: true, items: [] } })}>
            <Plus />
            Nueva versión
          </Button>
        </div>
      </div>
      {!entries.length && <Empty icon={Megaphone} title="No hay novedades" text="Añade la primera versión y saldrá en la página de CeroFiao." />}
      <div className="pn-cards pn-cards--wide">
        {entries.map((e, i) => {
          const off = e.published === false;
          return (
            <Card key={e.id || i} className="h-full gap-3" data-off={off || undefined}>
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <h3 className="truncate font-semibold">{e.title}</h3>
                  <p className="text-sm text-muted">{[fecha(e.date), plural(e.items.length, 'cambio', 'cambios')].filter(Boolean).join(' · ')}</p>
                </div>
                <Dropdown>
                  <Button isIconOnly size="sm" variant="ghost" aria-label={`Más de ${e.title}`}><Ellipsis /></Button>
                  <Dropdown.Popover placement="bottom end">
                    <Dropdown.Menu aria-label={e.title} onAction={act(e, i)} disabledKeys={[i === 0 && 'up', i === entries.length - 1 && 'down'].filter(Boolean)}>
                      <Dropdown.Item id="edit" textValue="Editar"><Pencil /><Label>Editar</Label></Dropdown.Item>
                      <Dropdown.Item id="toggle" textValue="Publicar">{off ? <Eye /> : <EyeSlash />}<Label>{off ? 'Publicar' : 'Pasar a borrador'}</Label></Dropdown.Item>
                      <Dropdown.Item id="up" textValue="Subir"><ArrowUp /><Label>Subir</Label></Dropdown.Item>
                      <Dropdown.Item id="down" textValue="Bajar"><ArrowDown /><Label>Bajar</Label></Dropdown.Item>
                      <Dropdown.Item id="drop" textValue="Eliminar" variant="danger"><TrashBin /><Label>Eliminar</Label></Dropdown.Item>
                    </Dropdown.Menu>
                  </Dropdown.Popover>
                </Dropdown>
              </div>
              <ul className="pn-list">{e.items.slice(0, 4).map((x, n) => <li key={n}>{x}</li>)}</ul>
              <div className="mt-auto flex flex-wrap items-center gap-1.5 pt-1">
                {i === 0 && <Chip size="sm" variant="soft" color="accent">La primera</Chip>}
                <Chip size="sm" variant="soft" color={off ? 'default' : 'success'}>{off ? 'Borrador' : 'Publicada'}</Chip>
                {e.tag && <Chip size="sm" variant="soft">{e.tag}</Chip>}
                {e.items.length > 4 && <span className="ml-auto text-xs text-muted">y {e.items.length - 4} más</span>}
              </div>
            </Card>
          );
        })}
      </div>
      {edit && (
        <Version
          entry={edit.entry}
          isNew={edit.i < 0}
          onClose={() => setEdit(null)}
          onSave={(entry) => saveEntries(edit.i < 0 ? [entry, ...entries] : entries.map((e, i) => (i === edit.i ? entry : e)), edit.i < 0 ? 'Versión añadida' : 'Versión guardada')}
        />
      )}
      <ConfirmDialog open={Boolean(drop)} title={`Eliminar «${drop?.title || ''}»`} text="Deja de salir en la página y no se puede recuperar." onClose={() => setDrop(null)} onConfirm={() => saveEntries(entries.filter((e) => e !== drop), 'Versión eliminada')} />
    </div>
  );
}

export function NovedadesStudio() {
  const { apk } = usePanel();
  const { go } = useRoute();
  const notes = apk?.notes || [];
  return (
    <Card className="gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <Card.Title>Versión {apk?.versionName || 'sin publicar'}</Card.Title>
          <Card.Description>{apk?.releasedAt ? `Del ${fecha(apk.releasedAt)}. ` : ''}Sale en la página y en el aviso de la app.</Card.Description>
        </div>
        <Button size="sm" variant="secondary" onPress={() => go('/apps/#studio/apk')}>
          <Pencil />
          Escribir en Versiones y APK
        </Button>
      </div>
      {notes.length ? <ul className="pn-list pn-list--cols">{notes.map((n, i) => <li key={i}>{n}</li>)}</ul> : <Empty icon={LogoAndroid} title="Esta versión no tiene novedades" text="Escríbelas al publicar la versión." />}
    </Card>
  );
}
