// Estudio de gráficos: el editor completo (barra, biblioteca, lienzo, ajustes y
// páginas) y la descarga. El dibujo está en motor.js; el diseño abierto, en estado.jsx.
import { useEffect, useState } from 'react';
import { ArrowDownToLine, ArrowLeft, ArrowUturnCcwLeft, ArrowUturnCwRight, Check, ChevronDown, ChevronLeft, ChevronRight, CloudSlash, Copy, LogoGooglePlay, Picture, Plus, SquareDashed, TrashBin } from '@gravity-ui/icons';
import { Button, ButtonGroup, Description, Dropdown, Input, Label, Modal, ProgressBar, ScrollShadow, Spinner, TextField, Tooltip, toast } from '@heroui/react';
import { encode, saveBlob, zip } from '../../store-export.js';
import { Biblioteca, TABS } from './Biblioteca.jsx';
import { Mini } from './Controles.jsx';
import { Escenario } from './Escenario.jsx';
import { StudioProvider, useStudio } from './estado.jsx';
import { assign } from './ficha.js';
import { Inspector } from './Inspector.jsx';
import { fontsOf, imagesOf, loadFonts, renderPage } from './motor.js';

const slug = (s) => s.normalize('NFD').replace(/[^\w\s-]/g, '').trim().toLowerCase().replace(/[\s_]+/g, '-') || 'grafico';

/** Las páginas a su tamaño real, dibujadas por el mismo motor que el lienzo: [{ blob, ext }]. */
async function draw(s, pages, type) {
  await Promise.all([s.images.loadAll(imagesOf(pages)), loadFonts(fontsOf(pages))]);
  const out = [];
  for (const page of pages) {
    const canvas = Object.assign(document.createElement('canvas'), { width: s.format.w, height: s.format.h });
    renderPage(canvas.getContext('2d', { willReadFrequently: true }), page, s.format, s.images);
    out.push(await encode(canvas, type));
    await new Promise((r) => setTimeout(r));
  }
  return out;
}

function Descargar() {
  const s = useStudio();
  const [busy, setBusy] = useState(false);
  const { design, page, pageIndex, format, app } = s;
  const many = design.pages.length > 1;
  const save = async (all, type) => {
    setBusy(true);
    try {
      const pages = all ? design.pages : [page];
      const made = await draw(s, pages, type);
      const name = (i, ext) => `${slug(app.name)}-${format.file}${many ? `-${String(i + 1).padStart(2, '0')}` : ''}.${ext}`;
      if (!all) saveBlob(made[0].blob, name(pageIndex, made[0].ext));
      else {
        const files = await Promise.all(made.map(async ({ blob, ext }, i) => ({ name: name(i, ext), bytes: new Uint8Array(await blob.arrayBuffer()) })));
        saveBlob(zip(files), `${slug(app.name)}-${format.file}.zip`);
      }
      toast.success(all ? `${pages.length} imágenes descargadas` : 'Imagen descargada');
    } catch (err) {
      toast.danger(err.message || 'No se pudo preparar la imagen.');
    } finally {
      setBusy(false);
    }
  };
  return (
    <ButtonGroup variant="secondary" size="sm">
      <Button isPending={busy} onPress={() => save(many, 'png')} aria-label="Descargar">
        {busy ? <Spinner size="sm" color="current" /> : <ArrowDownToLine />}
        <span className="max-sm:hidden">{many ? 'Descargar todas' : 'Descargar'}</span>
      </Button>
      <Dropdown>
        <Button isIconOnly aria-label="Más formas de descargar" isDisabled={busy}>
          <ButtonGroup.Separator />
          <ChevronDown />
        </Button>
        <Dropdown.Popover placement="bottom end">
          <Dropdown.Menu aria-label="Descargar" onAction={(k) => save(k.startsWith('all'), k.endsWith('jpeg') ? 'jpeg' : 'png')}>
            {[many && ['all-png', 'Todas en PNG', 'Un .zip con la calidad máxima'], many && ['all-jpeg', 'Todas en JPEG', 'Un .zip que pesa menos'], ['one-png', 'Esta página en PNG', `${format.w} × ${format.h}`], ['one-jpeg', 'Esta página en JPEG', 'Para enviarla o publicarla']].filter(Boolean).map(([id, label, note]) => (
              <Dropdown.Item key={id} id={id} textValue={label}>
                <Picture />
                <div className="flex flex-col">
                  <Label>{label}</Label>
                  <Description>{note}</Description>
                </div>
              </Dropdown.Item>
            ))}
          </Dropdown.Menu>
        </Dropdown.Popover>
      </Dropdown>
    </ButtonGroup>
  );
}

/** «Usar en la ficha»: guarda las imágenes en el panel, en la ficha de Google Play de la app. */
function Ficha({ authed }) {
  const s = useStudio();
  const { format, design, app } = s;
  const [open, setOpen] = useState(false);
  const [step, setStep] = useState(null);
  const feature = format.id === 'play-feature';
  if (format.group !== 'Google Play') return null;
  const n = design.pages.length;
  const run = async () => {
    setStep([0, n]);
    try {
      const made = await draw(s, design.pages, 'png');
      await assign(app.id, feature ? 'feature' : 'shots', made.map((m) => m.blob), (a, b) => setStep([a, b]));
      toast.success(feature ? 'El gráfico ya está en la ficha' : 'Las capturas ya están en la ficha');
      setOpen(false);
    } catch (err) {
      toast.danger(err.message);
    } finally {
      setStep(null);
    }
  };
  return (
    <>
      <Button size="sm" onPress={() => setOpen(true)} aria-label="Usar en la ficha">
        <LogoGooglePlay />
        <span className="max-sm:hidden">Usar en la ficha</span>
      </Button>
      <Modal isOpen={open} onOpenChange={(o) => !step && setOpen(o)}>
        <Modal.Backdrop>
          <Modal.Container>
            <Modal.Dialog className="sm:max-w-[460px]">
              <Modal.CloseTrigger />
              <Modal.Header>
                <Modal.Heading>{feature ? 'Poner el gráfico en la ficha' : `Poner ${n === 1 ? 'la captura' : `las ${n} capturas`} en la ficha`}</Modal.Heading>
              </Modal.Header>
              <Modal.Body className="flex flex-col gap-4">
                <div className="gr-assign">
                  {design.pages.slice(0, 5).map((p) => <Mini key={p.id} page={p} format={format} width={feature ? 300 : 70} />)}
                  {n > 5 && <span>+{n - 5}</span>}
                </div>
                <p className="text-sm text-muted">
                  {n === 1 ? 'Se guarda' : 'Se guardan'} en la ficha de Google Play de <b className="text-foreground">{app.name}</b>, dentro del panel, {feature ? 'en lugar del gráfico que hubiera' : 'en lugar de las que hubiera'}. Desde ahí {feature ? 'lo descargas para subirlo' : n === 1 ? 'la descargas para subirla' : 'las descargas para subirlas'} a Play Console.
                </p>
                {!feature && n < 2 && <p className="text-sm text-warning">Google Play pide dos capturas como mínimo.</p>}
                {!authed && <p className="text-sm text-warning">Inicia sesión en el panel para poder guardarlas. El diseño no se pierde.</p>}
                {step && (
                  <ProgressBar aria-label="Guardando" value={step[0]} maxValue={step[1]}>
                    <Label>Guardando {step[0]} de {step[1]}</Label>
                    <ProgressBar.Track>
                      <ProgressBar.Fill />
                    </ProgressBar.Track>
                  </ProgressBar>
                )}
              </Modal.Body>
              <Modal.Footer>
                <Button slot="close" variant="secondary" isDisabled={Boolean(step)}>Cancelar</Button>
                {authed ? <Button onPress={run} isPending={Boolean(step)}>Usar en la ficha</Button> : <Button onPress={() => location.assign('/admin/')}>Ir al panel</Button>}
              </Modal.Footer>
            </Modal.Dialog>
          </Modal.Container>
        </Modal.Backdrop>
      </Modal>
    </>
  );
}

function Superior({ onExit, authed }) {
  const s = useStudio();
  const icon = (label, Icon, props) => (
    <Tooltip delay={500}>
      <Button isIconOnly size="sm" variant="ghost" aria-label={label} {...props}>
        <Icon />
      </Button>
      <Tooltip.Content>{label}</Tooltip.Content>
    </Tooltip>
  );
  return (
    <header className="gr-top">
      {icon('Volver a los diseños', ArrowLeft, { onPress: onExit })}
      <img className="gr-appicon" src={s.app.icon} alt="" width="32" height="32" data-fit={s.app.iconFit} />
      <div className="gr-name">
        <TextField aria-label="Nombre del diseño" value={s.design.name} onChange={s.rename}>
          <Input />
        </TextField>
        <small>{s.format.name} · {s.format.w} × {s.format.h}</small>
      </div>
      <span className="gr-saved" data-state={s.saved}>
        {s.saved === 'saving' ? <Spinner size="sm" /> : s.saved === 'error' ? <CloudSlash /> : <Check />}
        <em>{s.saved === 'saving' ? 'Guardando' : s.saved === 'error' ? 'Sin guardar' : 'Guardado'}</em>
      </span>
      <span className="flex-1" />
      {icon('Deshacer', ArrowUturnCcwLeft, { onPress: s.undo, isDisabled: !s.canUndo })}
      {icon('Rehacer', ArrowUturnCwRight, { onPress: s.redo, isDisabled: !s.canRedo })}
      <Descargar />
      <Ficha authed={authed} />
    </header>
  );
}

function Paginas() {
  const s = useStudio();
  const { design, format, pageIndex } = s;
  const full = design.pages.length >= format.max;
  if (format.max === 1) return null;
  const tool = (label, Icon, onPress, off) => (
    <Tooltip delay={500}>
      <Button isIconOnly size="sm" variant="ghost" aria-label={label} isDisabled={off} onPress={onPress}>
        <Icon />
      </Button>
      <Tooltip.Content>{label}</Tooltip.Content>
    </Tooltip>
  );
  return (
    <footer className="gr-pages">
      <ScrollShadow orientation="horizontal" hideScrollBar size={18} className="min-w-0 flex-1">
        <div className="gr-pages__row" style={{ '--r': format.w / format.h }}>
          {design.pages.map((p, i) => (
            <button key={p.id} type="button" className="gr-page" data-on={i === pageIndex || undefined} aria-current={i === pageIndex ? 'true' : undefined} aria-label={`Página ${i + 1}`} onClick={() => s.setPage(i)}>
              <Mini page={p} format={format} width={Math.round(76 * (format.w / format.h))} />
              <span>{i + 1}</span>
            </button>
          ))}
          <button type="button" className="gr-page gr-page--new" disabled={full} aria-label="Añadir una página" onClick={s.addPage}>
            <Plus />
          </button>
        </div>
      </ScrollShadow>
      <div className="gr-pages__tools">
        {tool('Mover antes', ChevronLeft, () => s.movePage(pageIndex, -1), pageIndex === 0)}
        {tool('Mover después', ChevronRight, () => s.movePage(pageIndex, 1), pageIndex === design.pages.length - 1)}
        {tool('Duplicar la página', Copy, () => s.duplicatePage(pageIndex), full)}
        {tool('Eliminar la página', TrashBin, () => s.removePage(pageIndex), design.pages.length < 2)}
      </div>
    </footer>
  );
}

function Cuerpo({ onExit, authed }) {
  const s = useStudio();
  const [tab, setTab] = useState('plantillas');
  // En el teléfono el panel se abre encima del lienzo; «ajustes» es la pieza elegida.
  const narrow = useNarrow();
  const tabs = narrow ? [...TABS, { id: 'ajustes', label: s.element ? 'Ajustes' : 'Capas', icon: SquareDashed }] : TABS;
  const current = !narrow && (tab === 'ajustes' || !tab) ? 'plantillas' : tab;
  return (
    <div className="gr-app" data-open={Boolean(current) || undefined}>
      <Superior onExit={onExit} authed={authed} />
      <nav className="gr-rail" aria-label="Qué añadir">
        {tabs.map(({ id, label, icon: Icon }) => (
          <button key={id} type="button" data-on={current === id || undefined} aria-pressed={current === id} onClick={() => setTab(narrow && tab === id ? null : id)}>
            <Icon />
            {label}
          </button>
        ))}
      </nav>
      {current && <aside className="gr-side">{current === 'ajustes' ? <Inspector /> : <Biblioteca tab={current} />}</aside>}
      <Escenario />
      {!narrow && <aside className="gr-side gr-side--end"><Inspector /></aside>}
      <Paginas />
    </div>
  );
}

function useNarrow() {
  const [narrow, setNarrow] = useState(() => matchMedia('(max-width: 1023px)').matches);
  useEffect(() => {
    const mq = matchMedia('(max-width: 1023px)');
    const on = () => setNarrow(mq.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  return narrow;
}

export function Editor({ design, apps, authed, onExit }) {
  return (
    <StudioProvider key={design.id} initial={design} apps={apps}>
      <Cuerpo onExit={onExit} authed={authed} />
    </StudioProvider>
  );
}
