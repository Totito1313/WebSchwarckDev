// Cronología: todo lo que pasó, por días. El reporte diario del estudio (cada
// tarea con su tiempo, quién lo mandó, dificultades y observaciones), anuncios,
// avances, contenido, resultados y lo que mandó el propio cliente. Lo nuevo desde
// su última visita sale marcado. Mantener pulsado (o el clic derecho) sobre algo
// abre su menú: abrirlo, copiarlo, compartirlo y, si es tuyo o eres del estudio,
// editarlo o borrarlo. Al estudio, además, tocar una tarea del reporte la edita.
import { useMemo, useState } from 'react';
import { ArrowShapeTurnUpRight, ArrowUpRightFromSquare, CircleCheck, Clock, Comments, Copy, ListCheck, Pencil, Plus, Thunderbolt, TrashBin } from '@gravity-ui/icons';
import { Button, Card, Chip, Disclosure, toast } from '@heroui/react';
import { Empty, PageHeader } from '../../kit/parts.jsx';
import { Segment } from '../../kit/Segment.jsx';
import { useLongPress } from '../../kit/hooks.js';
import { ago, dayLabel, localDay, minutesText } from '../../../portal/kit.js';
import { app, can, commentsOf, feed, isMine, removeLocal, unread } from '../../../portal/state.js';
import { go, refresh, usePortal } from '../store.js';
import { PointMenu, Timeline, Widget } from '../../pro/index.js';
import { ConfirmDialog } from '../../negocio/fields.jsx';
import { Ico } from '../ui.jsx';
import { AnuncioModal } from './Crear.jsx';
import { edit } from '../estudio/Editores.jsx';

/** Lo que se puede hacer con algo de la cronología. */
function itemMenu(it) {
  const post = it.ref?.type === 'post' ? it.ref.row : null;
  const canEdit = Boolean(post) && app.studio;
  const canDelete = Boolean(post) && (app.studio || (post.kind === 'announcement' && isMine(post)));
  return [
    it.go && { id: 'open', label: 'Abrir', icon: ArrowUpRightFromSquare },
    post && { id: 'talk', label: 'Comentar', icon: Comments },
    { id: 'copy', label: 'Copiar el texto', icon: Copy },
    typeof navigator.share === 'function' && { id: 'share', label: 'Compartir', icon: ArrowShapeTurnUpRight },
    (canEdit || canDelete) && '-',
    canEdit && { id: 'edit', label: 'Editar', icon: Pencil },
    canDelete && { id: 'delete', label: 'Borrar', icon: TrashBin, danger: true },
  ].filter(Boolean);
}
const textOf = (it) => [it.title, it.body, it.report && it.report.done.map((w) => `· ${w.title}`).join('\n')].filter(Boolean).join('\n');

const FILTERS = [
  ['todo', 'Todo'],
  ['reportes', 'Reportes'],
  ['avances', 'Avances'],
  ['marketing', 'Marketing'],
  ['anuncios', 'Anuncios'],
  ['tuyo', 'Lo tuyo'],
];

/** El título de una tarea del reporte; al estudio, un botón que la edita. */
function WorkTitle({ w }) {
  if (!app.studio) return <span className="flex-1">{w.title}</span>;
  return (
    <button type="button" onClick={() => edit('work', { work: w })} className="flex-1 text-start outline-none hover:underline focus-visible:underline">
      {w.title}
    </button>
  );
}

function Report({ item, fresh }) {
  const { done, items, minutes, meta } = item.report;
  const doing = items.filter((w) => w.status === 'doing');
  return (
    <Card variant="secondary" className="gap-3 p-4">
      <div className="flex items-center justify-between gap-2">
        <span className="flex items-center gap-2 text-sm font-medium">
          {item.label}
          {fresh && (
            <Chip size="sm" color="accent" variant="soft">
              Nuevo
            </Chip>
          )}
        </span>
        <span className="text-xs text-muted">
          {done.length} hechas{minutes ? ` · ${minutesText(minutes)}` : ''}
        </span>
      </div>
      <ul className="flex flex-col gap-1.5 text-sm">
        {done.map((w) => (
          <li key={w.id} className="flex items-start gap-2">
            <CircleCheck className="mt-0.5 size-4 shrink-0 text-success" />
            <WorkTitle w={w} />
            {w.minutes ? <span className="shrink-0 text-xs text-muted">{minutesText(w.minutes)}</span> : null}
          </li>
        ))}
        {doing.map((w) => (
          <li key={w.id} className="flex items-start gap-2">
            <Thunderbolt className="mt-0.5 size-4 shrink-0 text-warning" />
            <WorkTitle w={w} />
            <span className="shrink-0 text-xs text-muted">en curso</span>
          </li>
        ))}
      </ul>
      {meta && (meta.author || meta.blockers || meta.notes) && (
        <Disclosure>
          <Disclosure.Heading>
            <Disclosure.Trigger className="flex items-center gap-1 text-xs text-muted">
              Notas del día
              <Disclosure.Indicator />
            </Disclosure.Trigger>
          </Disclosure.Heading>
          <Disclosure.Content>
            <Disclosure.Body className="mt-2 flex flex-col gap-1 text-sm">
              {meta.author && (
                <p className="flex items-center gap-1.5 text-muted">
                  <Clock className="size-3.5" />
                  Lo mandó {meta.author}
                  {meta.sent_at ? ` a las ${meta.sent_at.slice(0, 5)}` : ''}
                </p>
              )}
              {meta.blockers && (
                <p>
                  <b>Dificultades:</b> {meta.blockers}
                </p>
              )}
              {meta.notes && (
                <p>
                  <b>Observaciones:</b> {meta.notes}
                </p>
              )}
            </Disclosure.Body>
          </Disclosure.Content>
        </Disclosure>
      )}
    </Card>
  );
}

export function Cronologia({ filter = 'todo' }) {
  const [, v] = usePortal();
  const [menu, setMenu] = useState(null); // { at, it }
  const [removing, setRemoving] = useState(null);
  const [posting, setPosting] = useState(false);
  const current = FILTERS.some(([k]) => k === filter) ? filter : 'todo';
  const { days, fresh } = useMemo(() => {
    const items = feed().filter((x) => current === 'todo' || x.group === current);
    const byDay = new Map();
    for (const it of items) {
      const k = localDay(it.at);
      if (!byDay.has(k)) byDay.set(k, []);
      byDay.get(k).push(it);
    }
    return { days: [...byDay], fresh: new Set(unread().map((x) => x.id)), byId: new Map(items.map((it) => [it.id, it])) };
  }, [v, current]);
  const press = useLongPress((el, at) => {
    const it = days.flatMap(([, list]) => list).find((x) => x.id === el.getAttribute('data-item'));
    if (it) setMenu({ at, it });
  }, { selector: '[data-item]' });
  const run = async (id) => {
    const it = menu?.it;
    if (!it) return;
    if (id === 'open') go(it.go);
    if (id === 'talk') go(`#/hilo/post/${it.ref.row.id}`);
    if (id === 'copy') {
      try {
        await navigator.clipboard.writeText(textOf(it));
        toast.success('Copiado');
      } catch {
        toast.danger('No se pudo copiar');
      }
    }
    if (id === 'share') navigator.share?.({ title: it.title, text: textOf(it) }).catch(() => {});
    if (id === 'edit') edit('post', { post: it.ref.row });
    if (id === 'delete') setRemoving(it.ref.row);
  };

  const filterItems = useMemo(
    () => FILTERS.map(([k, label]) => ({ id: k, label, href: k === 'todo' ? '#/cronologia' : `#/cronologia/${k}` })),
    [],
  );

  return (
    <div className="flex flex-col gap-5">
      <PageHeader
        title="Cronología"
        description="Todo lo que pasó en tu proyecto, por días."
        actions={
          app.studio ? (
            <>
              <Button size="sm" variant="secondary" onPress={() => edit('report')}>
                <ListCheck />
                Reporte
              </Button>
              <Button size="sm" onPress={() => edit('post')}>
                <Plus />
                Publicar
              </Button>
            </>
          ) : (
            can('posts.create') && (
              <Button size="sm" variant="secondary" onPress={() => setPosting(true)}>
                <Plus />
                Publicar un aviso
              </Button>
            )
          )
        }
      />
      {posting && <AnuncioModal onClose={() => setPosting(false)} />}
      <Segment items={filterItems} value={current} label="Filtrar cronología" />
      <p className="-mt-2 text-xs text-muted">Mantén pulsado algo para ver qué puedes hacer con ello.</p>
      {days.length === 0 ? (
        <Empty icon={Clock} title="Nada por aquí todavía" text="Lo que vaya pasando aparecerá en esta lista." />
      ) : (
        days.map(([day, items]) => (
          <div key={day} className="select-none [-webkit-touch-callout:none]" {...press}>
            <Widget title={dayLabel(day)} action={<span>{items.length === 1 ? '1 evento' : `${items.length} eventos`}</span>}>
              <Timeline
                label={`Lo que pasó el ${dayLabel(day)}`}
                items={items.map((it) => {
                  const Icon = (p) => <Ico name={it.ico} className={p.className} />;
                  const isNew = fresh.has(it.id);
                  if (it.report)
                    return {
                      id: it.id,
                      title: it.title || 'Informe',
                      marker: { icon: Icon, color: it.color },
                      badge: isNew ? { label: 'Nuevo', color: 'accent' } : undefined,
                      trailing: ago(it.at),
                      children: <Report item={it} fresh={isNew} />,
                    };
                  return {
                    id: it.id,
                    title: it.go ? (
                      <a href={it.go} className="hover:underline">
                        {it.title}
                      </a>
                    ) : (
                      it.title
                    ),
                    marker: { icon: Icon, color: it.color },
                    badge: it.notifyAt
                      ? { label: `Programado · ${new Date(it.notifyAt).toLocaleString('es', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}`, color: 'warning' }
                      : isNew
                        ? { label: 'Nuevo', color: 'accent' }
                        : it.label
                          ? { label: it.label }
                          : undefined,
                    trailing: ago(it.at),
                    description:
                      it.ref?.type === 'post' ? (
                        <span className="flex flex-col items-start gap-1.5">
                          {it.body && <span className="line-clamp-3">{it.body}</span>}
                          <a href={`#/hilo/post/${it.ref.row.id}`} className="inline-flex items-center gap-1 text-xs font-medium text-accent hover:underline">
                            <Comments className="size-3.5" />
                            {((n) => (n ? `${n} ${n === 1 ? 'comentario' : 'comentarios'}` : 'Comentar'))(commentsOf('post', it.ref.row.id).length)}
                          </a>
                        </span>
                      ) : it.body ? (
                        <span className="line-clamp-3">{it.body}</span>
                      ) : undefined,
                  };
                })}
              />
            </Widget>
          </div>
        ))
      )}
      <PointMenu at={menu?.at} items={menu ? itemMenu(menu.it) : []} onClose={() => setMenu(null)} onAction={run} label="Acciones" />
      <ConfirmDialog
        open={Boolean(removing)}
        title="¿Borrarlo de la cronología?"
        text="Deja de verse para todos. No se puede deshacer."
        confirm="Borrar"
        onClose={() => setRemoving(null)}
        onConfirm={async () => {
          const row = removing;
          setRemoving(null);
          try {
            await app.backend.remove('posts', row.id);
            removeLocal('posts', row.id);
            refresh();
            toast('Borrado');
          } catch (err) {
            toast.danger('No se pudo borrar', { description: err.message });
          }
        }}
      />
    </div>
  );
}
