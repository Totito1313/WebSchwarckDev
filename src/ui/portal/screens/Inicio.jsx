// Inicio del cliente: saludo, los avisos (activar notificaciones, valorar el mes, el
// informe listo), «Hoy en tu proyecto» con su anillo de progreso, el tablón, lo que
// tiene que aprobar, lo que le pedimos, sus documentos pendientes, la próxima reunión,
// su proyecto y lo último que pasó.
import { useState } from 'react';
import { ArrowRight, CircleCheck, Plus, Thunderbolt } from '@gravity-ui/icons';
import { Alert, Button, Chip, Link, ProgressBar, ProgressCircle } from '@heroui/react';
import { PageHeader } from '../../kit/parts.jsx';
import { KpiGroup, Widget } from '../../pro/index.js';
import { ago, cap, dayDate, dueText, fDay, fShort, minutesText, money, todayKey } from '../../../portal/kit.js';
import {
  CHANNEL,
  CONTENT_STATUS,
  DOC_TYPE,
  POST_KIND,
  PRIORITY,
  can,
  channelsOf,
  currentProject,
  docState,
  doingNow,
  feed,
  pendingDocs,
  pendingTasks,
  toReview,
  unread,
  visibleContent,
  workToday,
} from '../../../portal/state.js';
import { usePortal } from '../store.js';
import { Bubble, Tone } from '../ui.jsx';
import { PushCard } from './Perfil.jsx';
import { RatingCard } from './Valoracion.jsx';
import { ReportCard } from './Informe.jsx';
import { MeetingCard } from './Reuniones.jsx';
import { AnuncioModal } from './Crear.jsx';

function greeting(name) {
  const h = new Date().getHours();
  const hello = h < 12 ? 'Buenos días' : h < 19 ? 'Buenas tardes' : 'Buenas noches';
  const first = String(name || '').trim().split(/\s+/)[0];
  return first ? `${hello}, ${first}` : hello;
}

export function FeedRow({ item, fresh }) {
  const body = item.report ? item.report.done.map((w) => w.title).slice(0, 3).join(' · ') : item.body;
  const inner = (
    <>
      <Bubble name={item.ico} color={item.color} />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="flex items-center gap-2 text-xs text-muted">
          {item.label}
          {fresh && (
            <Chip size="sm" color="accent" variant="soft">
              Nuevo
            </Chip>
          )}
        </span>
        <span className="truncate text-sm font-medium">{item.title}</span>
        {body && <span className="line-clamp-2 text-xs text-muted">{body}</span>}
      </span>
      <span className="shrink-0 text-xs text-muted">{ago(item.at)}</span>
    </>
  );
  const cls = 'flex items-start gap-3 rounded-2xl px-2 py-2.5';
  return item.go ? (
    <a href={item.go} className={`${cls} hover:bg-surface-secondary`}>
      {inner}
    </a>
  ) : (
    <div className={cls}>{inner}</div>
  );
}

export function Inicio() {
  const [app] = usePortal();
  const [posting, setPosting] = useState(false);
  const canPost = !app.studio && can('posts.create');
  const board = app.data.posts
    .filter((p) => p.kind === 'announcement' && !p.pinned)
    .sort((a, b) => new Date(b.occurred_at) - new Date(a.occurred_at))
    .slice(0, 3);
  const today = workToday();
  const done = today.filter((w) => w.status === 'done');
  const doing = doingNow();
  const minutes = done.reduce((s, w) => s + (Number(w.minutes) || 0), 0);
  const pinned = app.data.posts.find((p) => p.pinned && p.kind === 'announcement');
  const review = can('calendario') ? toReview() : [];
  const asks = can('peticiones') ? pendingTasks() : [];
  const docs = pendingDocs();
  const project = currentProject();
  const upcoming = can('calendario')
    ? visibleContent()
        .filter((c) => c.date >= todayKey() && c.status !== 'idea')
        .sort((a, b) => `${a.date}${a.time}`.localeCompare(`${b.date}${b.time}`))
        .slice(0, 4)
    : [];
  const news = new Set(unread().map((x) => x.id));
  const latest = feed().slice(0, 6);
  const pct = today.length ? Math.round((done.length / today.length) * 100) : 0;
  const stagesDone = project ? (project.stages || []).filter((s) => s.done).length : 0;

  const summaryKpis = [
    can('reporte') && {
      label: 'Hoy',
      value: `${done.length}/${today.length || 0}`,
      sub: minutes ? minutesText(minutes) : 'Tareas del día',
      tone: done.length > 0 && done.length === today.length ? 'var(--success)' : undefined,
      href: '#/cronologia/reportes',
    },
    can('calendario') && {
      label: 'Por aprobar',
      value: String(review.length),
      sub: review.length ? 'Esperan tu visto bueno' : 'Todo aprobado',
      tone: review.length ? 'var(--accent)' : undefined,
      href: '#/marketing',
    },
    can('peticiones') && {
      label: 'Te pedimos',
      value: String(asks.length),
      sub: asks.length ? 'Pendientes de entrega' : 'Nada pendiente',
      tone: asks.length ? 'var(--warning)' : undefined,
      href: '#/peticiones',
    },
    docs.length > 0 && {
      label: 'Documentos',
      value: String(docs.length),
      sub: 'Esperan algo de ti',
      tone: 'var(--warning)',
      href: '#/recursos',
    },
  ].filter(Boolean);

  return (
    <div className="flex flex-col gap-5">
      <PageHeader eyebrow={cap(fDay.format(new Date()))} title={greeting(app.member?.name)} description={app.client.welcome || undefined} />

      {pinned && (
        <Alert status="accent">
          <Alert.Indicator />
          <Alert.Content>
            <Alert.Title>{pinned.title}</Alert.Title>
            {pinned.body && <Alert.Description>{pinned.body}</Alert.Description>}
          </Alert.Content>
        </Alert>
      )}

      <PushCard />
      <RatingCard />
      <ReportCard />

      {summaryKpis.length >= 2 && (
        <Widget title="Tu resumen">
          <KpiGroup items={summaryKpis} />
        </Widget>
      )}

      {can('reporte') && (
        <Widget
          title="Hoy en tu proyecto"
          description={done.length ? `${done.length} hechas${minutes ? ` · ${minutesText(minutes)}` : ''}` : 'Actividad en vivo del estudio'}
          action={
            <Link href="#/cronologia/reportes" className="text-xs">
              Reportes
              <ArrowRight className="size-3" />
            </Link>
          }
        >
          <div className="flex flex-col gap-4">
            <div className="flex items-center gap-4">
              <ProgressCircle aria-label="Tareas de hoy" value={pct} size="lg" color="success">
                <ProgressCircle.Track>
                  <ProgressCircle.TrackCircle />
                  <ProgressCircle.FillCircle />
                </ProgressCircle.Track>
              </ProgressCircle>
              <div className="flex min-w-0 flex-col">
                <span className="sw-figure text-3xl">
                  {done.length}
                  <span className="text-muted">/{today.length || 0}</span>
                </span>
                <span className="text-xs text-muted">{done.length ? `tareas completadas${minutes ? ` · ${minutesText(minutes)}` : ''}` : 'Todavía no hay tareas hechas hoy'}</span>
              </div>
            </div>
            {doing.length > 0 && (
              <ul className="flex flex-col gap-1.5">
                {doing.map((w) => (
                  <li key={w.id} className="flex items-center gap-2 rounded-2xl bg-surface-secondary px-3 py-2 text-sm">
                    <Thunderbolt className="size-4 shrink-0 text-warning" />
                    <span className="flex-1 truncate">{w.title}</span>
                    <Chip size="sm" variant="soft" color="warning">
                      Ahora
                    </Chip>
                  </li>
                ))}
              </ul>
            )}
            {done.length > 0 && (
              <ul className="flex flex-col gap-1.5 text-sm">
                {done.slice(0, 4).map((w) => (
                  <li key={w.id} className="flex items-center gap-2">
                    <CircleCheck className="size-4 shrink-0 text-success" />
                    <span className="flex-1 truncate">{w.title}</span>
                    {w.minutes ? <span className="shrink-0 text-xs text-muted tabular-nums">{minutesText(w.minutes)}</span> : null}
                  </li>
                ))}
              </ul>
            )}
          </div>
        </Widget>
      )}

      {(board.length > 0 || canPost) && (
        <Widget
          title="Tablón"
          description="Avisos para tu equipo y para el estudio"
          bodyClassName={board.length ? 'p-2' : undefined}
          flush={board.length > 0}
          action={
            canPost && (
              <Button size="sm" variant="secondary" onPress={() => setPosting(true)}>
                <Plus />
                Publicar
              </Button>
            )
          }
        >
          {board.length ? (
            <ul className="flex flex-col">
              {board.map((p) => (
                <li key={p.id}>
                  <a href="#/cronologia/anuncios" className="flex items-start gap-3 rounded-2xl px-2.5 py-2.5 transition-colors hover:bg-surface-secondary active:scale-[0.99]">
                    <Bubble name={POST_KIND[p.kind]?.[1] || 'megaphone'} color={POST_KIND[p.kind]?.[2]} />
                    <span className="flex min-w-0 flex-1 flex-col">
                      <span className="truncate text-sm font-medium">{p.title}</span>
                      <span className="text-xs text-muted">
                        {p.origin === 'client' ? p.author || 'Tu equipo' : 'Schwarck'} · {ago(p.occurred_at)}
                      </span>
                    </span>
                  </a>
                </li>
              ))}
            </ul>
          ) : (
            <p className="text-sm text-muted">Comparte un aviso con tu equipo y con el estudio.</p>
          )}
        </Widget>
      )}
      {posting && <AnuncioModal onClose={() => setPosting(false)} />}

      {review.length > 0 && (
        <Widget title="Para aprobar" description={`${review.length} ${review.length === 1 ? 'publicación espera' : 'publicaciones esperan'} tu visto bueno`} flush bodyClassName="p-2">
          <ul className="flex flex-col">
            {review.map((c) => (
              <li key={c.id}>
                <a href={`#/marketing/pieza/${c.id}`} className="flex items-center gap-3 rounded-2xl px-2.5 py-2.5 transition-colors hover:bg-surface-secondary active:scale-[0.99]">
                  <Bubble name="sparkles" color={CHANNEL[channelsOf(c)[0]]?.[1]} />
                  <span className="flex min-w-0 flex-1 flex-col">
                    <span className="truncate text-sm font-medium">{c.title}</span>
                    <span className="text-xs text-muted">{cap(fDay.format(dayDate(c.date)))}</span>
                  </span>
                  <Chip size="sm" variant="soft" color="accent">
                    Revisar
                  </Chip>
                </a>
              </li>
            ))}
          </ul>
        </Widget>
      )}

      {asks.length > 0 && (
        <Widget
          title="Te pedimos"
          description={`${asks.length} ${asks.length === 1 ? 'petición pendiente' : 'peticiones pendientes'}`}
          flush
          bodyClassName="p-2"
          action={
            <Link href="#/peticiones" className="text-xs">
              Todas
              <ArrowRight className="size-3" />
            </Link>
          }
        >
          <ul className="flex flex-col">
            {asks.slice(0, 3).map((t) => {
              const [when, late] = t.due_date ? dueText(t.due_date) : ['Sin fecha', ''];
              return (
                <li key={t.id}>
                  <a href="#/peticiones" className="flex items-center gap-3 rounded-2xl px-2.5 py-2.5 transition-colors hover:bg-surface-secondary active:scale-[0.99]">
                    <Bubble name="inbox" color={PRIORITY[t.priority]?.[1]} />
                    <span className="flex min-w-0 flex-1 flex-col">
                      <span className="truncate text-sm font-medium">{t.title}</span>
                      <span className={`text-xs ${late === 'is-late' ? 'text-danger' : 'text-muted'}`}>{when}</span>
                    </span>
                  </a>
                </li>
              );
            })}
          </ul>
        </Widget>
      )}

      <div className="grid gap-4 md:grid-cols-2">
        {docs.length > 0 && (
          <Widget title="Facturas y documentos" description="Esperan algo de ti" flush bodyClassName="p-2">
            <ul className="flex flex-col">
              {docs.map((d) => {
                const [word, ico, color] = DOC_TYPE[d.type] || DOC_TYPE.invoice;
                const [stateLabel, stateColor] = docState(d);
                return (
                  <li key={d.id}>
                    <a href="#/documentos" className="flex items-center gap-3 rounded-2xl px-2.5 py-2.5 transition-colors hover:bg-surface-secondary active:scale-[0.99]">
                      <Bubble name={ico} color={color} />
                      <span className="flex min-w-0 flex-1 flex-col">
                        <span className="truncate text-sm font-medium">{d.title || `${word} ${d.number}`}</span>
                        <span className="text-xs text-muted tabular-nums">{money(Math.max(0, (d.total || 0) - (d.paid || 0)))}</span>
                      </span>
                      <Tone label={stateLabel} color={stateColor} />
                    </a>
                  </li>
                );
              })}
            </ul>
          </Widget>
        )}

        <MeetingCard />

        {project && (
          <Widget
            title={project.name}
            description={`${stagesDone} de ${(project.stages || []).length} etapas`}
            action={
              <Link href="#/proyecto" className="text-xs">
                Ver
                <ArrowRight className="size-3" />
              </Link>
            }
          >
            <ProgressBar value={project.tasks_total ? (project.tasks_done / project.tasks_total) * 100 : 0} size="sm" color="accent">
              <span className="text-sm">Tareas hechas</span>
              <ProgressBar.Output>{`${project.tasks_done}/${project.tasks_total}`}</ProgressBar.Output>
              <ProgressBar.Track>
                <ProgressBar.Fill />
              </ProgressBar.Track>
            </ProgressBar>
            <ol className="mt-3 flex flex-wrap gap-1.5">
              {(project.stages || []).map((s) => (
                <li key={s.name}>
                  <Chip size="sm" variant={s.done ? 'soft' : 'tertiary'} color={s.done ? 'success' : 'default'}>
                    {s.done && <CircleCheck className="size-3" />}
                    <Chip.Label>{s.name}</Chip.Label>
                  </Chip>
                </li>
              ))}
            </ol>
          </Widget>
        )}

        {upcoming.length > 0 && (
          <Widget
            title="Próximo en el calendario"
            flush
            bodyClassName="p-2"
            action={
              <Link href="#/marketing" className="text-xs">
                Calendario
                <ArrowRight className="size-3" />
              </Link>
            }
          >
            <ul className="flex flex-col">
              {upcoming.map((c) => (
                <li key={c.id}>
                  <a href={`#/marketing/pieza/${c.id}`} className="flex items-center gap-3 rounded-2xl px-2.5 py-2.5 transition-colors hover:bg-surface-secondary active:scale-[0.99]">
                    <span className="flex w-10 shrink-0 flex-col items-center rounded-xl bg-surface-secondary py-1">
                      <span className="text-[10px] uppercase text-muted">{fShort.format(dayDate(c.date)).split(' ')[1]?.replace('.', '')}</span>
                      <span className="sw-figure text-lg">{dayDate(c.date).getDate()}</span>
                    </span>
                    <span className="flex min-w-0 flex-1 flex-col">
                      <span className="truncate text-sm font-medium">{c.title}</span>
                      <span className="text-xs text-muted">{(c.time || '').slice(0, 5)}</span>
                    </span>
                    <Tone label={CONTENT_STATUS[c.status]?.[0]} color={CONTENT_STATUS[c.status]?.[1]} />
                  </a>
                </li>
              ))}
            </ul>
          </Widget>
        )}
      </div>

      {can('cronologia') && (
        <Widget
          title="Lo último"
          flush={latest.length > 0}
          bodyClassName={latest.length ? 'p-2' : undefined}
          action={
            <Link href="#/cronologia" className="text-xs">
              Cronología
              <ArrowRight className="size-3" />
            </Link>
          }
        >
          {latest.length ? (
            <ul className="flex flex-col">
              {latest.map((item) => (
                <li key={item.id}>
                  <FeedRow item={item} fresh={news.has(item.id)} />
                </li>
              ))}
            </ul>
          ) : (
            <p className="text-sm text-muted">Todavía no ha pasado nada.</p>
          )}
        </Widget>
      )}
    </div>
  );
}
