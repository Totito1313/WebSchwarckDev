// Estudio de gráficos: la entrada. Se elige la app, qué se va a hacer y se abre un
// diseño nuevo o uno de los guardados.
import { useEffect, useMemo, useState } from 'react';
import { Copy, Ellipsis, Picture, TrashBin } from '@gravity-ui/icons';
import { Button, Dropdown, Label, toast } from '@heroui/react';
import { ConfirmDialog } from '../kit/fields.jsx';
import { Empty } from '../kit/parts.jsx';
import { createImages, deleteDesign, listDesigns, saveDesign } from './almacen.js';
import { kitOf } from './contenido.js';
import { EnFicha } from './EnFicha.jsx';
import { newDesign } from './estado.jsx';
import { FORMATS, formatOf, imagesOf, renderPage } from './motor.js';
import { buildPage, newId, templatesFor } from './plantillas.js';

/** Una página pintada fuera del editor: espera a sus imágenes y se queda quieta. */
function Dibujo({ page, format, images }) {
  const width = Math.round(Math.min(200, (210 * format.w) / format.h));
  const [src, setSrc] = useState('');
  useEffect(() => {
    let live = true;
    images.loadAll(imagesOf([page])).then(() => {
      if (!live) return;
      const k = Math.min(2, devicePixelRatio || 1);
      const c = Object.assign(document.createElement('canvas'), { width: Math.round(width * k), height: Math.round((width * k * format.h) / format.w) });
      renderPage(c.getContext('2d'), page, format, images);
      setSrc(c.toDataURL('image/webp', 0.9));
    });
    return () => {
      live = false;
    };
  }, [page, format, images, width]);
  return <span className="gr-draw" data-ready={Boolean(src) || undefined} style={{ '--r': format.w / format.h }}>{src && <img src={src} alt="" />}</span>;
}

const ago = (t) => new Intl.DateTimeFormat('es-VE', { day: 'numeric', month: 'short', hour: 'numeric', minute: '2-digit' }).format(t);
/** La plantilla que enseña cada formato en su tarjeta. */
const SHOW = { 'play-phone': 'v-inclinado', 'play-feature': 'f-marca', 'ig-post': 'p-telefono', 'ig-square': 'p-lado', 'ig-story': 'v-fundido', wide: 'f-claro' };

export function Galeria({ app, apps, authed, onOpen }) {
  const images = useMemo(() => createImages(apps), [apps]);
  const kit = useMemo(() => kitOf(app), [app]);
  const [designs, setDesigns] = useState(null);
  const [drop, setDrop] = useState(null);
  const reload = () => listDesigns().then(setDesigns, () => setDesigns([]));
  useEffect(() => void reload(), []);
  const mine = (designs || []).filter((d) => d.app === app.id);
  const covers = useMemo(() => FORMATS.map((f) => {
    const list = templatesFor(f);
    const t = list.find((x) => x.id === SHOW[f.id] && (kit.shots.length || !x.shots)) || (kit.shots.length ? list[0] : list.find((x) => !x.shots) || list[0]);
    return { f, t, page: buildPage(t, f, kit) };
  }), [kit]);

  const create = async (format, template) => {
    const design = newDesign(app, format, { template });
    await saveDesign(design).catch(() => toast.warning('Este navegador no deja guardar: descarga el diseño antes de cerrar.'));
    onOpen(design);
  };
  return (
    <div className="flex flex-col gap-8">
      <section className="flex flex-col gap-4">
        <h2 className="gr-h2">Crear</h2>
        <div className="gr-formats">
          {covers.map(({ f, t, page }) => (
            <button key={f.id} type="button" className="gr-format" onClick={() => create(f, t)}>
              <span className="gr-format__art"><Dibujo page={page} format={f} images={images} /></span>
              <b>{f.name}</b>
              <small>{f.group} · {f.w} × {f.h}</small>
            </button>
          ))}
        </div>
      </section>
      <section className="flex flex-col gap-4">
        <h2 className="gr-h2">Tus diseños de {app.name}</h2>
        {designs && !mine.length && <Empty icon={Picture} title="Todavía no hay diseños" text="Elige arriba qué quieres hacer. Se guardan solos en este navegador." />}
        <div className="gr-designs">
          {mine.map((d) => {
            const f = formatOf(d.format);
            return (
              <article key={d.id} className="gr-design">
                <button type="button" onClick={() => onOpen(d)} aria-label={`Abrir ${d.name}`}>
                  <span className="gr-format__art"><Dibujo page={d.pages[0]} format={f} images={images} /></span>
                </button>
                <div className="gr-design__foot">
                  <div className="min-w-0">
                    <b>{d.name}</b>
                    <small>{d.pages.length === 1 ? '1 página' : `${d.pages.length} páginas`} · {ago(d.updatedAt)}</small>
                  </div>
                  <Dropdown>
                    <Button isIconOnly size="sm" variant="ghost" aria-label={`Más de ${d.name}`}><Ellipsis /></Button>
                    <Dropdown.Popover placement="bottom end">
                      <Dropdown.Menu aria-label={d.name} onAction={(k) => (k === 'copy' ? saveDesign({ ...d, id: newId(), name: `${d.name} (copia)` }).then(reload) : setDrop(d))}>
                        <Dropdown.Item id="copy" textValue="Duplicar"><Copy /><Label>Duplicar</Label></Dropdown.Item>
                        <Dropdown.Item id="drop" textValue="Eliminar" variant="danger"><TrashBin /><Label>Eliminar</Label></Dropdown.Item>
                      </Dropdown.Menu>
                    </Dropdown.Popover>
                  </Dropdown>
                </div>
              </article>
            );
          })}
        </div>
      </section>
      {authed && (
        <section className="flex flex-col gap-4">
          <h2 className="gr-h2">En la ficha de Google Play</h2>
          <EnFicha app={app} />
        </section>
      )}
      <ConfirmDialog open={Boolean(drop)} title={`Eliminar «${drop?.name || ''}»`} text="Se borra de este navegador y no se puede recuperar. Las imágenes ya descargadas o puestas en la ficha se quedan." onClose={() => setDrop(null)} onConfirm={() => deleteDesign(drop.id).then(reload)} />
    </div>
  );
}
