// Estudio de gráficos: lo que se puede poner en la página. Plantillas, textos,
// imágenes, adornos y fondos, cada uno en su pestaña.
import { memo, useEffect, useMemo, useRef, useState } from 'react';
import { ArrowUpFromLine, Circle, CircleDashed, Font, LayoutCellsLarge, MagicWand, Minus, Palette, Picture, Shapes4, Square, TrashBin } from '@gravity-ui/icons';
import { Button, ScrollShadow, toast } from '@heroui/react';
import { SwitchField } from '../kit/SwitchField.jsx';
import { SelectField } from '../kit/fields.jsx';
import { addUpload, deleteUpload, listUploads } from './almacen.js';
import { BLOCKS, placeBlock } from './bloques.js';
import { otherShot, thumbOf } from './contenido.js';
import { ColorControl, Deslizador, Mini, Opciones } from './Controles.jsx';
import { useStudio } from './estado.jsx';
import { BACKGROUNDS, DECOS, backgroundCss } from './motor.js';
import { PIECES, buildPage, contentOf, templatesFor } from './plantillas.js';

export const TABS = [
  { id: 'plantillas', label: 'Plantillas', icon: LayoutCellsLarge },
  { id: 'texto', label: 'Texto', icon: Font },
  { id: 'imagenes', label: 'Imágenes', icon: Picture },
  { id: 'adornos', label: 'Adornos', icon: Shapes4 },
  { id: 'fondo', label: 'Fondo', icon: Palette },
];

const Titulo = ({ children, action }) => (
  <div className="gr-title">
    <h3>{children}</h3>
    {action}
  </div>
);

// ── Plantillas ──

function Plantillas() {
  const s = useStudio();
  const { format, kit, page, pageIndex, design } = s;
  const [all, setAll] = useState(false);
  const list = templatesFor(format);
  // Las miniaturas enseñan tus textos y tus capturas, no unos de muestra.
  const keep = useMemo(() => contentOf(page), [page]);
  const key = JSON.stringify([keep.copy, keep.shots]);
  const pages = useMemo(() => list.map((t) => buildPage(t, format, kit, { n: pageIndex, keep: JSON.parse(key).reduce((o, v, i) => ({ ...o, [['copy', 'shots'][i]]: v }), {}), dark: design.dark })), [list, format, kit, pageIndex, key, design.dark]);
  const wide = format.w > format.h;
  return (
    <>
      <Titulo>Plantillas</Titulo>
      {design.pages.length > 1 && <SwitchField size="sm" isSelected={all} onChange={setAll} label="Cambiar todas las páginas" />}
      <div className={`gr-grid ${wide ? 'gr-grid--1' : ''}`}>
        {list.map((t, i) => (
          <button key={t.id} type="button" className="gr-tile" data-on={page.template === t.id || undefined} onClick={() => s.applyTemplate(t, all)}>
            <Mini page={pages[i]} format={format} width={wide ? 264 : 126} />
            <span>{t.name}</span>
          </button>
        ))}
      </div>
      {format.max > 1 && kit.copy.length > 1 && (
        <div className="gr-box">
          <p className="gr-label">Hacer la serie completa</p>
          <p className="gr-hint">Una página por cada mensaje de {kit.app.name}. Sustituye a las que hay ahora.</p>
          <Button size="sm" variant="secondary" fullWidth onPress={() => s.buildSeries([list.find((t) => t.id === page.template) || list[0]])}>
            <MagicWand />
            Con esta plantilla
          </Button>
          <Button size="sm" variant="secondary" fullWidth onPress={() => s.buildSeries(list.filter((t) => t.shots === 1 || !kit.shots.length).slice(0, 5))}>
            <MagicWand />
            Combinando varias
          </Button>
        </div>
      )}
    </>
  );
}

// ── Texto ──

const BLOCK_FORMAT = { id: 'bloque', w: 1000, h: 800 };
function Texto() {
  const s = useStudio();
  const { kit, page, pageIndex, format } = s;
  const bgKey = JSON.stringify(page.bg);
  const minis = useMemo(() => BLOCKS.map((b) => ({ bg: JSON.parse(bgKey), els: placeBlock(b, BLOCK_FORMAT, kit, pageIndex, 1) })), [kit, pageIndex, bgKey]);
  const put = (role, value) => {
    const el = page.els.find((e) => e.role === role);
    if (el) s.patchEl(el.id, { text: value });
    else s.addText({ text: value, role, ...(role === 'subtitle' ? { weight: 400, size: 42 * (Math.min(format.w, format.h) / 1080), lh: 1.3 } : {}) });
  };
  return (
    <>
      <Titulo>Texto</Titulo>
      <div className="flex flex-col gap-2">
        <Button variant="secondary" fullWidth className="gr-add-title" onPress={() => s.addText({ text: 'Escribe un título' })}>Añadir un título</Button>
        <Button variant="secondary" fullWidth onPress={() => s.addText({ text: 'Escribe un subtítulo', weight: 500, size: 46 * (Math.min(format.w, format.h) / 1080), lh: 1.25, tracking: -0.01 })}>Añadir un subtítulo</Button>
        <Button variant="secondary" fullWidth size="sm" onPress={() => s.addText({ text: 'Escribe aquí un párrafo con los detalles.', weight: 400, size: 32 * (Math.min(format.w, format.h) / 1080), lh: 1.4, tracking: 0 })}>Añadir un párrafo</Button>
      </div>
      <div className="grid grid-cols-3 gap-2">
        {[['Etiqueta', { text: 'Etiqueta' }], ['Botón', { look: 'boton', text: 'Descárgala', fill: '#ffffff' }], ['Ficha', { look: 'ficha', text: 'Dato', value: '100', size: 46 * (Math.min(format.w, format.h) / 1080) }]].map(([name, o]) => (
          <Button key={name} size="sm" variant="secondary" onPress={() => s.addChip(o)}>{name}</Button>
        ))}
      </div>
      <Titulo>Bloques</Titulo>
      <div className="gr-grid">
        {BLOCKS.map((b, i) => (
          <button key={b.id} type="button" className="gr-tile" onClick={() => s.add(placeBlock(b, format, kit, pageIndex))}>
            <Mini page={minis[i]} format={BLOCK_FORMAT} width={126} />
            <span>{b.name}</span>
          </button>
        ))}
      </div>
      <Titulo>Textos de {kit.app.name}</Titulo>
      <div className="flex flex-col gap-2">
        {kit.copy.map((c) => (
          <button key={c.title} type="button" className="gr-copy" onClick={() => { put('title', c.title); put('subtitle', c.subtitle); if (page.els.some((e) => e.role === 'badge')) put('badge', c.badge); }}>
            <b>{c.title}</b>
            <span>{c.subtitle}</span>
          </button>
        ))}
      </div>
    </>
  );
}

// ── Imágenes ──

function Imagenes() {
  const s = useStudio();
  const { kit, apps, element, design } = s;
  const [uploads, setUploads] = useState([]);
  const input = useRef(null);
  useEffect(() => void listUploads().then(setUploads, () => {}), []);
  const urls = useMemo(() => new Map(uploads.map((u) => [u.id, URL.createObjectURL(u.blob)])), [uploads]);
  useEffect(() => () => urls.forEach((u) => URL.revokeObjectURL(u)), [urls]);

  const upload = async (files) => {
    for (const file of files) {
      try {
        const item = await addUpload(file);
        setUploads((l) => [item, ...l]);
      } catch {
        toast.danger(`No se pudo leer ${file.name}. Usa JPG, PNG o WebP.`);
      }
    }
  };
  /** Con un teléfono elegido, le cambia la pantalla; si no, pone uno nuevo. */
  const useShot = (id) => (element?.type === 'phone' ? s.patchEl(element.id, { shot: id }) : s.addPhone(id));
  const useUpload = (u) => {
    if (element?.type === 'phone') s.patchEl(element.id, { shot: u.id });
    else if (element?.type === 'image') s.patchEl(element.id, { src: u.id, fit: undefined, fill: undefined });
    else s.addImage(u.id, u.w, u.h);
  };
  const tall = (u) => u.h / u.w > 1.6;
  return (
    <>
      <Titulo>Capturas de {kit.app.name}</Titulo>
      {kit.shots.length > 0 ? (
        <>
          <Opciones label="Modo" value={design.dark === false ? 'light' : 'dark'} onChange={(v) => s.setShotsTheme(v === 'dark')} options={[['dark', 'Oscuro'], ['light', 'Claro']]} />
          <p className="gr-hint">{element?.type === 'phone' ? 'Toca una para cambiar la pantalla del teléfono elegido.' : 'Toca una para añadir un teléfono con ella.'}</p>
          <div className="gr-shots">
            {kit.shots.map(({ id, name }) => {
              const shot = otherShot(id, design.dark !== false);
              return (
                <button key={id} type="button" className="gr-tile" data-on={element?.shot === shot || undefined} onClick={() => useShot(shot)}>
                  <img src={thumbOf(shot, apps)} alt="" loading="lazy" width="108" height="240" />
                  <span>{name}</span>
                </button>
              );
            })}
          </div>
        </>
      ) : (
        <p className="gr-hint">Esta app todavía no tiene capturas. Súbelas aquí abajo y tócalas para ponerlas en un teléfono.</p>
      )}
      <Titulo>Marca</Titulo>
      <div className="grid grid-cols-2 gap-2">
        <Button size="sm" variant="secondary" onPress={s.addBrand}>Icono y nombre</Button>
        <Button size="sm" variant="secondary" onPress={() => s.addImage(kit.icon, 300, 300, { radius: 0.24, fit: kit.iconFit, fill: kit.iconFill, zoom: kit.iconFit === 'contain' ? 0.82 : 1, w: 260, h: 260 })}>Solo el icono</Button>
      </div>
      <Titulo>Tus imágenes</Titulo>
      <input ref={input} type="file" accept="image/png,image/jpeg,image/webp" multiple hidden onChange={(e) => { upload([...e.target.files]); e.target.value = ''; }} />
      <Button variant="secondary" fullWidth onPress={() => input.current.click()}>
        <ArrowUpFromLine />
        Subir imágenes
      </Button>
      {uploads.length > 0 && (
        <div className="gr-grid">
          {uploads.map((u) => (
            <div key={u.id} className="gr-upload">
              <button type="button" className="gr-tile" onClick={() => useUpload(u)}>
                <img src={urls.get(u.id)} alt={u.name} />
              </button>
              <div className="gr-upload__bar">
                {tall(u) && <Button size="sm" variant="secondary" onPress={() => s.addPhone(u.id)}>En teléfono</Button>}
                <Button size="sm" variant="secondary" isIconOnly aria-label={`Quitar ${u.name}`} onPress={() => deleteUpload(u.id).then(() => setUploads((l) => l.filter((x) => x.id !== u.id)))}>
                  <TrashBin />
                </Button>
              </div>
            </div>
          ))}
        </div>
      )}
    </>
  );
}

// ── Adornos ──

const DECO_FORMAT = { id: 'adorno', w: 300, h: 300 };
function Adornos() {
  const s = useStudio();
  const { kit } = s;
  const minis = useMemo(() => DECOS.map((d) => ({ bg: { kind: 'galeria', id: 'carbon' }, els: [PIECES.deco({ deco: d.id, x: 150, y: 150, w: d.wide ? 200 : 290, h: d.wide ? 64 : 290, color: kit.color, strength: 1, seed: 21 })] })), [kit.color]);
  const shapes = [
    ['Cuadro', Square, { radius: 0 }], ['Tarjeta', Square, { radius: 0.12 }], ['Círculo', Circle, { shape: 'ellipse' }], ['Contorno', CircleDashed, { outline: true, stroke: 8, radius: 0.12 }], ['Línea', Minus, { h: 8, w: 420, radius: 0.5 }],
    ['Velo', Palette, { h: 700, w: 1080, fill: '#000000', fill2: '#000000', a1: 0, a2: 0.9, angle: 180, name: 'Velo' }],
  ];
  return (
    <>
      <Titulo>Formas</Titulo>
      <div className="grid grid-cols-2 gap-2">
        {shapes.map(([name, Icon, o]) => (
          <Button key={name} size="sm" variant="secondary" onPress={() => s.addShape(o)}>
            <Icon />
            {name}
          </Button>
        ))}
      </div>
      <Titulo>Adornos</Titulo>
      <div className="gr-grid gr-grid--3">
        {DECOS.map((d, i) => (
          <button key={d.id} type="button" className="gr-tile" onClick={() => s.addDeco(d.id, d.wide)}>
            <Mini page={minis[i]} format={DECO_FORMAT} width={84} />
            <span>{d.name}</span>
          </button>
        ))}
      </div>
      <p className="gr-hint">Los adornos grandes se eligen con un toque y se mueven con el siguiente.</p>
    </>
  );
}

// ── Fondo ──

export function Fondo() {
  const s = useStudio();
  const { page, design, images } = s;
  const bg = page.bg || {};
  const [all, setAll] = useState(false);
  const input = useRef(null);
  const set = (patch, key) => s.setBackground((b) => ({ ...b, ...patch }), all, key);
  const stops = bg.stops?.length ? bg.stops : ['#0a2638', '#0b0d10'];
  const pick = async (file) => {
    if (!file) return;
    try {
      const item = await addUpload(file);
      await images.load(item.id);
      s.setBackground((b) => ({ ink: b.ink, grain: b.grain, kind: 'imagen', image: item.id, dim: 0.45, blur: 0, fy: 0.5 }), all);
    } catch {
      toast.danger('No se pudo leer la imagen. Usa JPG, PNG o WebP.');
    }
  };
  return (
    <>
      <Titulo>Fondo</Titulo>
      {design.pages.length > 1 && <SwitchField size="sm" isSelected={all} onChange={setAll} label="Cambiar todas las páginas" />}
      <div className="gr-swatches">
        {BACKGROUNDS.map((b) => (
          <button key={b.id} type="button" aria-label={b.name} title={b.name} data-on={(bg.kind !== 'propio' && bg.kind !== 'imagen' && bg.id === b.id) || undefined} style={{ background: backgroundCss(b) }} onClick={() => s.setBackground((x) => ({ kind: 'galeria', id: b.id, grain: x.grain }), all)} />
        ))}
      </div>
      <Titulo>Tus colores</Titulo>
      <ColorControl label="Arriba" value={stops[0]} onChange={(c) => s.setBackground((b) => ({ ink: b.ink, grain: b.grain, kind: 'propio', angle: b.angle, stops: [c, (b.stops || stops)[1]] }), all, 'stop')} />
      <ColorControl label="Abajo" value={stops[1]} onChange={(c) => s.setBackground((b) => ({ ink: b.ink, grain: b.grain, kind: 'propio', angle: b.angle, stops: [(b.stops || stops)[0], c] }), all, 'stop')} />
      {bg.kind === 'propio' && <Deslizador label="Ángulo" value={bg.angle ?? 180} max={360} unit="°" onChange={(v) => set({ angle: v }, 'angle')} />}
      <Titulo>Una imagen</Titulo>
      <input ref={input} type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={(e) => { pick(e.target.files[0]); e.target.value = ''; }} />
      <Button variant="secondary" fullWidth onPress={() => input.current.click()}>
        <ArrowUpFromLine />
        {bg.kind === 'imagen' ? 'Cambiar la imagen' : 'Subir una imagen'}
      </Button>
      {bg.kind === 'imagen' && (
        <>
          <Deslizador label="Oscurecer" value={Math.round((bg.dim ?? 0.45) * 100)} unit=" %" onChange={(v) => set({ dim: v / 100 }, 'dim')} />
          <Deslizador label="Desenfoque" value={bg.blur || 0} max={60} onChange={(v) => set({ blur: v }, 'blur')} />
          <Deslizador label="Encuadre vertical" value={Math.round((bg.fy ?? 0.5) * 100)} unit=" %" onChange={(v) => set({ fy: v / 100 }, 'fy')} />
          <Deslizador label="Acercar" value={bg.zoom || 1} min={1} max={3} step={0.05} show={(v) => `${v.toFixed(2)}×`} onChange={(v) => set({ zoom: v }, 'zoom')} />
        </>
      )}
      <Titulo>Acabado</Titulo>
      <Deslizador label="Grano" value={Math.round((bg.grain || 0) * 100)} max={40} unit=" %" onChange={(v) => set({ grain: v / 100 }, 'grain')} />
      <SelectField label="Color de los textos" value={bg.ink || 'auto'} onChange={(v) => set({ ink: v === 'auto' ? undefined : v })} options={[['auto', 'Según el fondo'], ['light', 'Claros'], ['dark', 'Oscuros']]} />
    </>
  );
}

const PANELS = { plantillas: Plantillas, texto: Texto, imagenes: Imagenes, adornos: Adornos, fondo: Fondo };

export const Biblioteca = memo(function Biblioteca({ tab }) {
  const Panel = PANELS[tab];
  const ref = useRef(null);
  useEffect(() => {
    if (ref.current) ref.current.scrollTop = 0;
  }, [tab]);
  return (
    <ScrollShadow ref={ref} className="gr-panel" size={20}>
      <div key={tab} className="gr-panel__in">
        <Panel />
      </div>
    </ScrollShadow>
  );
});
