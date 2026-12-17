// Estudio de gráficos: los controles que comparten los paneles.
import { useEffect, useRef } from 'react';
import { ColorArea, ColorField, ColorPicker, ColorSlider, ColorSwatch, ColorSwatchPicker, Label, Slider, ToggleButton, ToggleButtonGroup, parseColor } from '@heroui/react';
import { useStudio } from './estado.jsx';
import { renderPage } from './motor.js';

const PRESETS = ['#ffffff', '#f7fafc', '#b4c0ca', '#12161b', '#000000', '#00e5ff', '#0071bc', '#1d4ed8', '#7c3aed', '#be185d', '#ff3b30', '#f97316', '#eab308', '#22c55e', '#14b8a6'];
const safe = (hex) => {
  try {
    return parseColor(hex);
  } catch {
    return parseColor('#000000');
  }
};

/** Un color: la muestra abre los de la app, los de siempre, el selector y el código. */
export function ColorControl({ label, value, onChange, fallback = '#ffffff' }) {
  const { kit } = useStudio();
  const color = safe(value || fallback);
  const set = (c) => c && onChange(c.toString('hex').toLowerCase());
  return (
    <ColorPicker value={color} onChange={set}>
      <ColorPicker.Trigger className="gr-color">
        <Label>{label}</Label>
        <ColorSwatch size="sm" />
      </ColorPicker.Trigger>
      <ColorPicker.Popover className="flex w-64 flex-col gap-3">
        <ColorSwatchPicker aria-label="Colores" value={color} onChange={set} className="flex-wrap">
          {[...new Set([kit.color, ...PRESETS])].map((c) => (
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

export function Deslizador({ label, value, onChange, min = 0, max = 100, step = 1, unit = '', show }) {
  return (
    <Slider value={value} onChange={onChange} minValue={min} maxValue={max} step={step}>
      <Label>{label}</Label>
      <Slider.Output>{() => (show ? show(value) : `${Math.round(value)}${unit}`)}</Slider.Output>
      <Slider.Track>
        <Slider.Fill />
        <Slider.Thumb />
      </Slider.Track>
    </Slider>
  );
}

/** Opciones con icono (o texto corto) en una fila; una siempre elegida. */
export function Opciones({ label, value, onChange, options }) {
  return (
    <div className="gr-row">
      <span className="gr-label">{label}</span>
      <ToggleButtonGroup aria-label={label} size="sm" selectionMode="single" disallowEmptySelection selectedKeys={new Set([value])} onSelectionChange={(k) => onChange([...k][0])}>
        {options.map(([id, text, Icon], i) => (
          <ToggleButton key={id} id={id} isIconOnly={Boolean(Icon)} aria-label={text}>
            {i > 0 && <ToggleButtonGroup.Separator />}
            {Icon ? <Icon /> : text}
          </ToggleButton>
        ))}
      </ToggleButtonGroup>
    </div>
  );
}

/** Una página pintada en pequeño, con el mismo motor que la exporta. */
export function Mini({ page, format, width, label }) {
  const { images, tick } = useStudio();
  const ref = useRef(null);
  useEffect(() => {
    const c = ref.current;
    const k = (width * Math.min(2, devicePixelRatio || 1)) / format.w;
    const [w, h] = [Math.round(format.w * k), Math.round(format.h * k)];
    if (c.width !== w || c.height !== h) Object.assign(c, { width: w, height: h });
    renderPage(c.getContext('2d'), page, format, images);
  }, [page, format, width, images, tick]);
  return <canvas ref={ref} role="img" aria-label={label || ''} style={{ aspectRatio: `${format.w} / ${format.h}` }} />;
}
