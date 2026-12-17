// Panel › Sitio web: la foto del titular en la portada (/#fundador, lo que revisa
// Payoneer), cómo responde cada página pública y lo de desarrollo.
import { useEffect, useRef, useState } from 'react';
import { ArrowRotateRight, ArrowUpFromLine, ArrowUpRightFromSquare, Code, TrashBin } from '@gravity-ui/icons';
import { Button, Card, Chip, toast } from '@heroui/react';
import { ConfirmDialog } from '../kit/fields.jsx';
import { PageHeader, Panel } from '../kit/parts.jsx';
import { shrinkImage, usePanel } from './datos.jsx';
import { AppIcon, Fila, fecha } from './piezas.jsx';
import { Vista } from './Vista.jsx';

function Foto() {
  const { photo, savePhoto, deletePhoto } = usePanel();
  const input = useRef(null);
  const [busy, setBusy] = useState(false);
  const [over, setOver] = useState(false);
  const [asking, setAsking] = useState(false);
  const src = photo && `/api/perfil/foto?v=${encodeURIComponent(photo.updatedAt)}`;
  const take = async (file) => {
    if (!file || busy) return;
    setBusy(true);
    try {
      await savePhoto(await shrinkImage(file));
    } catch (err) {
      toast.danger(err.message);
    } finally {
      setBusy(false);
    }
  };
  const Marco = ({ kind, label }) => (
    <figure className="pn-photo" data-kind={kind}>
      <div>{src ? <img src={src} alt="" /> : <span aria-hidden="true">AS</span>}</div>
      <figcaption>{label}</figcaption>
    </figure>
  );
  return (
    <Card
      className="h-full gap-5"
      data-over={over || undefined}
      onDragOver={(e) => { e.preventDefault(); setOver(true); }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => { e.preventDefault(); setOver(false); take(e.dataTransfer.files[0]); }}
    >
      <Card.Header>
        <Card.Title>Tu foto en la portada</Card.Title>
        <Card.Description>Sale junto a tu nombre y tus datos de contacto. Es lo que revisa Payoneer.</Card.Description>
      </Card.Header>
      <div className="flex items-end justify-center gap-5 py-2">
        <Marco kind="tall" label="En el ordenador" />
        <Marco kind="square" label="En el teléfono" />
      </div>
      <p className="text-sm text-muted">{photo ? `Puesta el ${fecha(photo.updatedAt)}. ` : 'Ahora se ven tus iniciales. '}Mejor vertical y con la cara arriba. También puedes soltarla aquí.</p>
      <div className="mt-auto flex flex-wrap gap-2">
        <Button isPending={busy} onPress={() => input.current.click()}>
          <ArrowUpFromLine />
          {photo ? 'Cambiar foto' : 'Subir foto'}
        </Button>
        {photo && (
          <Button variant="secondary" isDisabled={busy} onPress={() => setAsking(true)}>
            <TrashBin />
            Quitar
          </Button>
        )}
      </div>
      <input ref={input} type="file" accept="image/*" hidden onChange={(e) => { take(e.target.files[0]); e.target.value = ''; }} />
      <ConfirmDialog open={asking} title="Quitar la foto de la portada" text="En su lugar se verán tus iniciales." confirm="Quitar" onClose={() => setAsking(false)} onConfirm={deletePhoto} />
    </Card>
  );
}

function Paginas() {
  const { apps } = usePanel();
  const pages = [
    { id: 'home', title: 'Portada', path: '/', href: '/', media: <img className="pn-ico" src="/favicon.svg" alt="" width="36" height="36" style={{ width: 36, height: 36 }} />, external: true },
    ...apps.filter((a) => a.page?.startsWith('/')).map((a) => ({ id: a.id, title: a.name, path: a.page, href: `/apps/#${a.id}/pagina`, media: <AppIcon app={a} size="sm" /> })),
    ...apps.filter((a) => a.privacy?.startsWith('/')).map((a) => ({ id: `${a.id}-p`, title: `Privacidad de ${a.name}`, path: a.privacy, href: a.privacy, media: <AppIcon app={a} size="sm" />, external: true })),
  ];
  const [state, setState] = useState({});
  const [round, setRound] = useState(0);
  const key = pages.map((p) => p.path).join();
  useEffect(() => {
    let live = true;
    setState({});
    for (const path of key.split(',')) {
      const t0 = performance.now();
      fetch(path, { method: 'HEAD', cache: 'no-store' }).then((r) => r.ok, () => false).then((ok) => live && setState((s) => ({ ...s, [path]: { ok, ms: Math.round(performance.now() - t0) } })));
    }
    return () => {
      live = false;
    };
  }, [key, round]);
  return (
    <Panel
      title="Páginas"
      description="Si responden ahora mismo"
      className="h-full"
      action={<Button isIconOnly size="sm" variant="ghost" aria-label="Volver a comprobar" onPress={() => setRound((n) => n + 1)}><ArrowRotateRight /></Button>}
    >
      <div className="-mx-2 flex flex-col">
        {pages.map((p) => {
          const s = state[p.path];
          return <Fila key={p.id} href={p.href} external={p.external} media={p.media} title={p.title} note={`schwarckdev.com${p.path === '/' ? '' : p.path}${s?.ok ? ` · ${s.ms} ms` : ''}`} end={<Chip size="sm" variant="soft" color={!s ? 'default' : s.ok ? 'success' : 'danger'}>{!s ? '…' : s.ok ? 'En línea' : 'No abre'}</Chip>} />;
        })}
      </div>
    </Panel>
  );
}

export function Sitio() {
  return (
    <div className="flex flex-col gap-6">
      <PageHeader
        title="Sitio web"
        description="La portada y las páginas públicas de schwarckdev.com."
        actions={(
          <>
            <Button variant="secondary" onPress={() => location.assign('/admin/ui/')}>
              <Code />
              Componentes
            </Button>
            <Button variant="secondary" onPress={() => open('/', '_blank', 'noopener')}>
              <ArrowUpRightFromSquare />
              Abrir la portada
            </Button>
          </>
        )}
      />
      <div className="pn-pair">
        <Foto />
        <Paginas />
      </div>
      <section className="flex flex-col gap-3">
        <h2 className="text-lg font-semibold">La portada, en vivo</h2>
        <Vista src="/" title="Portada de schwarckdev.com" height={560} />
      </section>
    </div>
  );
}
