// Las imágenes que tiene puesta la ficha de Google Play de una app: el gráfico de
// funciones y las capturas, para verlas en grande y descargarlas. La usan el estudio
// de gráficos y el panel (Apps › Google Play).
import { useEffect, useState } from 'react';
import { ArrowDownToLine, LogoGooglePlay, TrashBin } from '@gravity-ui/icons';
import { Button, Modal, Skeleton, toast } from '@heroui/react';
import { saveBlob, zip } from '../../store-export.js';
import { Empty } from '../kit/parts.jsx';
import { assignReady, loadMedia, mediaUrl, removeMedia } from './ficha.js';
import './ficha.css';

const slotName = (slot) => (slot === 'feature' ? 'Gráfico de funciones' : `Captura ${slot.slice(5)}`);
const extOf = (type) => ({ 'image/png': 'png', 'image/webp': 'webp' })[type] || 'jpg';

export function EnFicha({ app, hint = 'Abre un diseño y pulsa «Usar en la ficha».' }) {
  const [media, setMedia] = useState(null);
  const [open, setOpen] = useState(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let live = true;
    setMedia(null);
    loadMedia(app.id).then((m) => live && setMedia(m), () => live && setMedia({}));
    return () => {
      live = false;
    };
  }, [app.id]);

  if (!media) return <Skeleton className="h-44 rounded-3xl" />;
  const slots = Object.keys(media).sort((a, b) => (a === 'feature' ? -1 : b === 'feature' ? 1 : a.localeCompare(b)));
  if (!slots.length) {
    const put = async () => {
      setBusy(true);
      try {
        setMedia(await assignReady(app));
        toast.success('La ficha ya tiene su gráfico y sus capturas');
      } catch (err) {
        toast.danger(err.message);
      } finally {
        setBusy(false);
      }
    };
    return (
      <Empty
        icon={LogoGooglePlay}
        title="La ficha todavía no tiene imágenes"
        text={app.ready ? `Hay un gráfico y ${app.ready.shots.length} capturas ya hechos. Ponlos con un toque o haz los tuyos en Gráficos.` : hint}
        action={app.ready && <Button size="sm" isPending={busy} onPress={put}>Poner las que ya están hechas</Button>}
      />
    );
  }

  const download = async () => {
    setBusy(true);
    try {
      const files = await Promise.all(slots.map(async (slot) => {
        const res = await fetch(mediaUrl(app.id, slot, media[slot]));
        if (!res.ok) throw new Error('No se pudo descargar una de las imágenes.');
        return { name: `${slot === 'feature' ? 'grafico-de-funciones' : `captura-0${slot.slice(5)}`}.${extOf(media[slot].type)}`, bytes: new Uint8Array(await res.arrayBuffer()) };
      }));
      saveBlob(zip(files), `ficha-${app.id}.zip`);
    } catch (err) {
      toast.danger(err.message);
    } finally {
      setBusy(false);
    }
  };
  const shots = slots.filter((s) => s !== 'feature').length;
  return (
    <div className="fi">
      <div className="fi-head">
        <p className="text-sm text-muted">{[media.feature && 'Gráfico de funciones', shots && (shots === 1 ? '1 captura' : `${shots} capturas`)].filter(Boolean).join(' y ')}, a su tamaño exacto.</p>
        <Button size="sm" variant="secondary" onPress={download} isPending={busy}>
          <ArrowDownToLine />
          Descargar todo
        </Button>
      </div>
      <div className="fi-row">
        {slots.map((slot) => (
          <button key={slot} type="button" data-wide={slot === 'feature' || undefined} aria-label={`Ver ${slotName(slot)}`} onClick={() => setOpen(slot)}>
            <img src={mediaUrl(app.id, slot, media[slot])} alt="" loading="lazy" />
          </button>
        ))}
      </div>
      <Modal isOpen={Boolean(open)} onOpenChange={(o) => !o && setOpen(null)}>
        <Modal.Backdrop>
          <Modal.Container>
            <Modal.Dialog className={open === 'feature' ? 'sm:max-w-[860px]' : 'sm:max-w-[440px]'}>
              <Modal.CloseTrigger />
              <Modal.Header>
                <Modal.Heading>{open && slotName(open)}</Modal.Heading>
              </Modal.Header>
              <Modal.Body>{open && <img className="mx-auto max-h-[70dvh] rounded-xl" src={mediaUrl(app.id, open, media[open])} alt={slotName(open)} />}</Modal.Body>
              <Modal.Footer>
                <Button variant="danger-soft" onPress={() => removeMedia(app.id, open).then((m) => { setMedia(m); setOpen(null); }, (e) => toast.danger(e.message))}>
                  <TrashBin />
                  Quitar de la ficha
                </Button>
                <Button onPress={async () => saveBlob(await (await fetch(mediaUrl(app.id, open, media[open]))).blob(), `${app.id}-${open}.${extOf(media[open].type)}`)}>
                  <ArrowDownToLine />
                  Descargar
                </Button>
              </Modal.Footer>
            </Modal.Dialog>
          </Modal.Container>
        </Modal.Backdrop>
      </Modal>
    </div>
  );
}
