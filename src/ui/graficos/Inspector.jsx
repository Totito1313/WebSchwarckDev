// Estudio de gráficos: los ajustes de la pieza elegida y, si no hay ninguna, las
// capas de la página.
import { useMemo } from 'react';
import {
  ArrowDownToLine, ArrowRotateRight, ArrowUpToLine, ChevronDown, ChevronLeft, ChevronUp, Circle, Copy, Eye, EyeSlash, Font, Frame, Lock, LockOpen, MagicWand, ObjectAlignBottom, ObjectAlignCenterHorizontal,
  ObjectAlignCenterVertical, ObjectAlignLeft, ObjectAlignRight, ObjectAlignTop, Picture, Shapes4, Smartphone, SquareLetterT, Star, TextAlignCenter, TextAlignLeft, TextAlignRight, TrashBin,
} from '@gravity-ui/icons';
import { Button, Input, Label, ScrollShadow, TextArea, TextField, Tooltip } from '@heroui/react';
import { NumberStepper } from '../pro/NumberStepper.jsx';
import { SelectField } from '../kit/fields.jsx';
import { SwitchField } from '../kit/SwitchField.jsx';
import { otherShot, thumbOf } from './contenido.js';
import { ColorControl, Deslizador, Opciones } from './Controles.jsx';
import { useStudio } from './estado.jsx';
import { DECOS, FONTS, fontOf, paletteOf, sizeOf, weightOf } from './motor.js';

const WEIGHTS = { 400: 'Normal', 500: 'Media', 600: 'Seminegrita', 700: 'Negrita', 800: 'Extranegrita' };
const KIND = { text: ['Texto', Font], phone: ['Teléfono', Smartphone], image: ['Imagen', Picture], brand: ['Marca', Star], chip: ['Ficha', SquareLetterT], shape: ['Forma', Frame], deco: ['Adorno', Shapes4] };
const ROLE = { title: 'Titular', subtitle: 'Subtítulo', badge: 'Etiqueta', icon: 'Icono', photo: 'Foto' };
/** Cómo se llama una pieza en la lista de capas. */
function nameOf(el, kit) {
  if (el.name) return el.name;
  const shot = el.shot && kit.shots.find((x) => x.id === el.shot.replace(/-dark$/, ''));
  if (shot) return `Teléfono · ${shot.name}`;
  if (el.type === 'text' || el.type === 'chip' || el.type === 'brand') return el.text?.trim().slice(0, 40) || KIND[el.type][0];
  if (el.type === 'deco') return DECOS.find((d) => d.id === el.deco)?.name || 'Adorno';
  return ROLE[el.role] || KIND[el.type][0];
}

const Accion = ({ label, icon: Icon, ...props }) => (
  <Tooltip delay={500}>
    <Button isIconOnly size="sm" variant="ghost" aria-label={label} {...props}>
      <Icon />
    </Button>
    <Tooltip.Content>{label}</Tooltip.Content>
  </Tooltip>
);

// ── Por tipo ──

function DeTexto({ el, set }) {
  const { page } = useStudio();
  const ink = paletteOf(page);
  const font = fontOf(el.font);
  return (
    <>
      <TextField value={el.text} onChange={(v) => set({ text: v }, 'text')}>
        <Label>Texto</Label>
        <TextArea rows={3} />
      </TextField>
      <SelectField label="Letra" value={el.font} onChange={(v) => set({ font: v })} options={FONTS.map((f) => [f.id, f.name])} />
      {font.weights.length > 1 && <SelectField label="Grosor" value={String(weightOf(el.font, el.weight))} onChange={(v) => set({ weight: Number(v) })} options={font.weights.map((w) => [String(w), WEIGHTS[w]])} />}
      <NumberStepper label="Tamaño" value={Math.round(el.size)} min={10} max={900} step={2} onChange={(v) => set({ size: v }, 'size')} />
      <Opciones label="Alinear" value={el.align || 'left'} onChange={(v) => set({ align: v })} options={[['left', 'Izquierda', TextAlignLeft], ['center', 'Centro', TextAlignCenter], ['right', 'Derecha', TextAlignRight]]} />
      <ColorControl label="Color" value={el.color} fallback={el.role === 'subtitle' ? ink.sub : ink.title} onChange={(v) => set({ color: v }, 'color')} />
      <SwitchField size="sm" label="Degradado" isSelected={Boolean(el.color2)} onChange={(on) => set({ color2: on ? '#00e5ff' : undefined })} />
      {el.color2 && <ColorControl label="Segundo color" value={el.color2} onChange={(v) => set({ color2: v }, 'color2')} />}
      <SwitchField size="sm" label="Resaltado" isSelected={Boolean(el.mark)} onChange={(on) => set({ mark: on ? '#0071bc' : undefined })} />
      {el.mark && <ColorControl label="Color del resaltado" value={el.mark} onChange={(v) => set({ mark: v }, 'mark')} />}
      <SwitchField size="sm" label="Repartir las líneas" isSelected={el.balance !== false} onChange={(v) => set({ balance: v })} />
      <SwitchField size="sm" label="Mayúsculas" isSelected={Boolean(el.upper)} onChange={(v) => set({ upper: v })} />
      <SwitchField size="sm" label="Sombra" isSelected={Boolean(el.shadow)} onChange={(v) => set({ shadow: v })} />
      <Deslizador label="Interlineado" value={el.lh ?? 1.1} min={0.8} max={2} step={0.02} show={(v) => v.toFixed(2)} onChange={(v) => set({ lh: v }, 'lh')} />
      <Deslizador label="Espacio entre letras" value={Math.round((el.tracking || 0) * 1000)} min={-80} max={300} onChange={(v) => set({ tracking: v / 1000 }, 'tracking')} />
    </>
  );
}

function DeTelefono({ el, set }) {
  const { kit, apps, design } = useStudio();
  return (
    <>
      {kit.shots.length > 0 && (
        <div className="gr-strip">
          {kit.shots.map(({ id, name }) => {
            const shot = otherShot(id, design.dark !== false);
            return (
              <button key={id} type="button" title={name} aria-label={name} data-on={el.shot === shot || undefined} onClick={() => set({ shot })}>
                <img src={thumbOf(shot, apps)} alt="" width="54" height="120" loading="lazy" />
              </button>
            );
          })}
        </div>
      )}
      <SelectField label="Marco" value={el.frame || 'dark'} onChange={(v) => set({ frame: v })} options={[['dark', 'Negro'], ['light', 'Plateado'], ['gold', 'Dorado'], ['blue', 'Azul'], ['none', 'Sin marco']]} />
      <SwitchField size="sm" label="Sombra" isSelected={el.shadow !== false} onChange={(v) => set({ shadow: v })} />
    </>
  );
}

function DeImagen({ el, set }) {
  return (
    <>
      <Deslizador label="Esquinas" value={Math.round((el.radius || 0) * 200)} unit=" %" onChange={(v) => set({ radius: v / 200 }, 'radius')} />
      <Opciones label="Ajuste" value={el.fit === 'contain' ? 'contain' : 'cover'} onChange={(v) => set({ fit: v === 'contain' ? 'contain' : undefined })} options={[['cover', 'Llenar'], ['contain', 'Entera']]} />
      <Deslizador label="Acercar" value={el.zoom || 1} min={0.5} max={4} step={0.05} show={(v) => `${v.toFixed(2)}×`} onChange={(v) => set({ zoom: v }, 'zoom')} />
      {el.fit !== 'contain' && (
        <>
          <Deslizador label="Encuadre horizontal" value={Math.round((el.fx ?? 0.5) * 100)} unit=" %" onChange={(v) => set({ fx: v / 100 }, 'fx')} />
          <Deslizador label="Encuadre vertical" value={Math.round((el.fy ?? 0.5) * 100)} unit=" %" onChange={(v) => set({ fy: v / 100 }, 'fy')} />
        </>
      )}
      <SwitchField size="sm" label="Sombra" isSelected={Boolean(el.shadow)} onChange={(v) => set({ shadow: v })} />
    </>
  );
}

function DeMarca({ el, set }) {
  const { page } = useStudio();
  return (
    <>
      <TextField value={el.text} onChange={(v) => set({ text: v }, 'text')}>
        <Label>Nombre</Label>
        <Input />
      </TextField>
      <ColorControl label="Color" value={el.color} fallback={paletteOf(page).title} onChange={(v) => set({ color: v }, 'color')} />
      <NumberStepper label="Tamaño" value={Math.round(el.h)} min={16} max={600} step={2} onChange={(v) => set({ h: v }, 'size')} />
    </>
  );
}

function DeFicha({ el, set }) {
  return (
    <>
      <Opciones label="Aspecto" value={el.look || 'pill'} onChange={(v) => set({ look: v })} options={[['pill', 'Etiqueta'], ['boton', 'Botón'], ['ficha', 'Dato']]} />
      <TextField value={el.text} onChange={(v) => set({ text: v }, 'text')}>
        <Label>{el.look === 'ficha' ? 'Qué es' : 'Texto'}</Label>
        <Input />
      </TextField>
      {el.look === 'ficha' && (
        <TextField value={el.value || ''} onChange={(v) => set({ value: v }, 'value')}>
          <Label>Dato</Label>
          <Input />
        </TextField>
      )}
      <NumberStepper label="Tamaño" value={Math.round(el.size)} min={10} max={300} step={2} onChange={(v) => set({ size: v }, 'size')} />
      <ColorControl label="Fondo" value={el.fill} fallback="#191e25" onChange={(v) => set({ fill: v }, 'fill')} />
      <ColorControl label="Letra" value={el.color} onChange={(v) => set({ color: v }, 'color')} />
      {(el.fill || el.color) && <Button size="sm" variant="tertiary" onPress={() => set({ fill: undefined, color: undefined })}>Colores automáticos</Button>}
    </>
  );
}

function DeForma({ el, set }) {
  return (
    <>
      <SelectField label="Forma" value={el.shape || 'rect'} onChange={(v) => set({ shape: v })} options={[['rect', 'Rectángulo'], ['ellipse', 'Círculo'], ['triangle', 'Triángulo']]} />
      <ColorControl label="Color" value={el.fill} onChange={(v) => set({ fill: v }, 'fill')} />
      <Deslizador label="Fuerza del color" value={Math.round((el.a1 ?? 1) * 100)} unit=" %" onChange={(v) => set({ a1: v / 100 }, 'a1')} />
      <SwitchField size="sm" label="Degradado" isSelected={Boolean(el.fill2)} onChange={(on) => set(on ? { fill2: '#000000', a2: 1, angle: 180 } : { fill2: undefined })} />
      {el.fill2 && (
        <>
          <ColorControl label="Segundo color" value={el.fill2} onChange={(v) => set({ fill2: v }, 'fill2')} />
          <Deslizador label="Fuerza del segundo" value={Math.round((el.a2 ?? 1) * 100)} unit=" %" onChange={(v) => set({ a2: v / 100 }, 'a2')} />
          <Deslizador label="Ángulo" value={el.angle ?? 180} max={360} unit="°" onChange={(v) => set({ angle: v }, 'angle')} />
        </>
      )}
      {(el.shape || 'rect') === 'rect' && <Deslizador label="Esquinas" value={Math.round((el.radius || 0) * 200)} unit=" %" onChange={(v) => set({ radius: v / 200 }, 'radius')} />}
      <Deslizador label="Contorno" value={el.stroke || 0} max={60} onChange={(v) => set({ stroke: v }, 'stroke')} />
      <SwitchField size="sm" label="Solo el contorno" isSelected={Boolean(el.outline)} onChange={(v) => set({ outline: v, stroke: v && !el.stroke ? 8 : el.stroke })} />
      <SwitchField size="sm" label="Sombra" isSelected={Boolean(el.shadow)} onChange={(v) => set({ shadow: v })} />
    </>
  );
}

const SEEDED = new Set(['mancha', 'destellos', 'bokeh', 'confeti']);
function DeAdorno({ el, set }) {
  const { page } = useStudio();
  return (
    <>
      <SelectField label="Adorno" value={el.deco} onChange={(v) => set({ deco: v })} options={DECOS.map((d) => [d.id, d.name])} />
      <ColorControl label="Color" value={el.color} fallback={paletteOf(page).tone} onChange={(v) => set({ color: v }, 'color')} />
      <Deslizador label="Intensidad" value={Math.round((el.strength ?? 0.5) * 100)} unit=" %" onChange={(v) => set({ strength: v / 100 }, 'strength')} />
      {SEEDED.has(el.deco) && (
        <Button size="sm" variant="secondary" onPress={() => set({ seed: 2 + Math.floor(Math.random() * 9000) })}>
          <MagicWand />
          Otra variante
        </Button>
      )}
    </>
  );
}

const BY_TYPE = { text: DeTexto, phone: DeTelefono, image: DeImagen, brand: DeMarca, chip: DeFicha, shape: DeForma, deco: DeAdorno };

// ── La pieza elegida ──

function Pieza() {
  const s = useStudio();
  const { element: el, format } = s;
  const set = (patch, key) => s.patchEl(el.id, patch, key);
  const Body = BY_TYPE[el.type];
  const [kind, Icon] = KIND[el.type];
  const { w, h } = sizeOf(el);
  const m = Math.round(Math.min(format.w, format.h) * 0.08);
  const align = [
    ['A la izquierda', ObjectAlignLeft, { x: m + w / 2 }], ['Centrar a lo ancho', ObjectAlignCenterVertical, { x: format.w / 2 }], ['A la derecha', ObjectAlignRight, { x: format.w - m - w / 2 }],
    ['Arriba', ObjectAlignTop, { y: m + h / 2 }], ['Centrar a lo alto', ObjectAlignCenterHorizontal, { y: format.h / 2 }], ['Abajo', ObjectAlignBottom, { y: format.h - m - h / 2 }],
  ];
  return (
    <>
      <div className="gr-head">
        <Button isIconOnly size="sm" variant="ghost" aria-label="Volver a las capas" onPress={() => s.select(null)}>
          <ChevronLeft />
        </Button>
        <Icon className="size-4 text-muted" />
        <b>{ROLE[el.role] || kind}</b>
        <span className="flex-1" />
        <Accion label={el.locked ? 'Soltar' : 'Fijar'} icon={el.locked ? Lock : LockOpen} onPress={() => set({ locked: !el.locked })} />
        <Accion label="Duplicar" icon={Copy} onPress={() => s.duplicateEl(el)} />
        <Accion label="Eliminar" icon={TrashBin} onPress={() => s.removeEl(el.id)} />
      </div>
      <Body key={el.id} el={el} set={set} />
      <div className="gr-title"><h3>Posición</h3></div>
      <div className="gr-tools">{align.map(([label, I, patch]) => <Accion key={label} label={label} icon={I} onPress={() => set(patch)} />)}</div>
      <div className="gr-tools">
        <Accion label="Traer al frente" icon={ArrowUpToLine} onPress={() => s.place(el.id, 'front')} />
        <Accion label="Subir una capa" icon={ChevronUp} onPress={() => s.place(el.id, 1)} />
        <Accion label="Bajar una capa" icon={ChevronDown} onPress={() => s.place(el.id, -1)} />
        <Accion label="Enviar al fondo" icon={ArrowDownToLine} onPress={() => s.place(el.id, 'back')} />
        <Accion label="Enderezar" icon={ArrowRotateRight} isDisabled={!el.rot} onPress={() => set({ rot: 0 })} />
      </div>
      <div className="grid grid-cols-2 gap-3">
        <NumberStepper size="sm" label="Horizontal" value={Math.round(el.x)} step={2} onChange={(v) => set({ x: v }, 'x')} />
        <NumberStepper size="sm" label="Vertical" value={Math.round(el.y)} step={2} onChange={(v) => set({ y: v }, 'y')} />
        {el.type !== 'chip' && el.type !== 'brand' && <NumberStepper size="sm" label="Ancho" value={Math.round(el.w)} min={10} step={2} onChange={(v) => set({ w: v }, 'w')} />}
        {['shape', 'image', 'deco'].includes(el.type) && <NumberStepper size="sm" label="Alto" value={Math.round(el.h)} min={4} step={2} onChange={(v) => set({ h: v }, 'h')} />}
      </div>
      <Deslizador label="Giro" value={Math.round(el.rot || 0)} min={-180} max={180} unit="°" onChange={(v) => set({ rot: v }, 'rot')} />
      <Deslizador label="Opacidad" value={Math.round((el.opacity ?? 1) * 100)} unit=" %" onChange={(v) => set({ opacity: v / 100 }, 'opacity')} />
    </>
  );
}

// ── Las capas ──

function Capas() {
  const s = useStudio();
  const layers = useMemo(() => [...s.page.els].reverse(), [s.page.els]);
  return (
    <>
      <div className="gr-title"><h3>Capas</h3></div>
      <p className="gr-hint">Toca una pieza, aquí o en la página, para cambiarla. La de más arriba tapa a las demás.</p>
      <ul className="gr-layers">
        {layers.map((el) => {
          const Icon = KIND[el.type][1];
          const name = nameOf(el, s.kit);
          return (
            <li key={el.id} data-off={el.hidden || undefined}>
              <button type="button" onClick={() => s.select(el.id)}>
                {el.type === 'shape' && el.shape === 'ellipse' ? <Circle /> : <Icon />}
                <span>{name}</span>
              </button>
              <Accion label={el.locked ? `Soltar ${name}` : `Fijar ${name}`} icon={el.locked ? Lock : LockOpen} onPress={() => s.patchEl(el.id, { locked: !el.locked })} />
              <Accion label={el.hidden ? `Enseñar ${name}` : `Ocultar ${name}`} icon={el.hidden ? EyeSlash : Eye} onPress={() => s.patchEl(el.id, { hidden: !el.hidden })} />
            </li>
          );
        })}
      </ul>
      {!layers.length && <p className="gr-hint">La página está vacía. Elige una plantilla o añade un texto.</p>}
    </>
  );
}

export function Inspector() {
  const { element } = useStudio();
  return (
    <ScrollShadow className="gr-panel" size={20}>
      <div key={element?.id || 'capas'} className="gr-panel__in">{element ? <Pieza /> : <Capas />}</div>
    </ScrollShadow>
  );
}
