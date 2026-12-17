// Panel › Inicio: cómo está cada app, lo que toca hacer y lo último que pasó.
import { useMemo } from 'react';
import { ArrowRight, Briefcase, Camera, CircleCheck, FileText, Globe, LogoAndroid, Megaphone, Star } from '@gravity-ui/icons';
import { Card, Chip } from '@heroui/react';
import { PLAY_STEPS, PLAY_TODO, PLAY_TRACKS, playDone, playLine, playOf, playStarted } from '../../apps-data.js';
import { Empty, PageHeader, Panel } from '../kit/parts.jsx';
import { Timeline } from '../pro/Timeline.jsx';
import { KpiGroup } from '../pro/Widget.jsx';
import { AppIcon, Avance, Fila, fecha, plural } from './piezas.jsx';
import { usePanel } from './datos.jsx';

const hello = () => {
  const h = new Date().getHours();
  return h < 12 ? 'Buenos días' : h < 19 ? 'Buenas tardes' : 'Buenas noches';
};

/** Lo pendiente de todas las apps: primero las reseñas y lo que ya está en curso. */
function todoOf({ apps, play, reviews }) {
  const out = [];
  const pending = reviews.filter((r) => r.status === 'pending').length;
  for (const app of apps) {
    if (app.id === 'cerofiao' && pending) out.push({ id: 'resenas', app, title: `Revisar ${plural(pending, 'reseña nueva', 'reseñas nuevas')}`, note: `${app.name} › Reseñas`, href: `/apps/#${app.id}/resenas`, rank: 0 });
    const p = playOf(app.id, play[app.id]);
    if (!playStarted(p)) continue;
    for (const s of [...PLAY_STEPS, ...PLAY_TRACKS]) {
      if (p[s.id] === 'done') continue;
      const part = s.id === 'grafico' || s.id === 'capturas' ? 'graficos' : 'play';
      out.push({ id: `${app.id}:${s.id}`, app, title: PLAY_TODO[s.id], note: `${app.name} › ${part === 'play' ? 'Google Play' : 'Gráficos'}`, href: `/apps/#${app.id}/${part}`, doing: p[s.id] === 'doing', rank: p[s.id] === 'doing' ? 1 : 2 });
    }
  }
  return out.sort((a, b) => a.rank - b.rank);
}

/** Lo último que pasó, de lo más nuevo a lo más viejo. */
function newsOf({ entries, reviews, apk, photo }) {
  const out = [];
  for (const e of entries.filter((x) => x.published !== false && x.date).slice(0, 4)) out.push({ id: `n-${e.id}`, at: e.date, title: `CeroFiao: ${e.title}`, description: e.items[0], marker: { icon: Megaphone, color: 'var(--sw-blue)' } });
  for (const r of reviews.slice(0, 4)) out.push({ id: `r-${r.id}`, at: r.createdAt, title: `Reseña de ${r.name}`, description: r.text, marker: { icon: Star, color: 'var(--sw-orange)' }, badge: r.status === 'pending' ? { label: 'Por revisar', color: 'warning' } : undefined });
  if (apk?.releasedAt) out.push({ id: 'apk', at: apk.releasedAt, title: `Schwarck Studio ${apk.versionName}`, description: apk.notes?.[0] || 'Nueva versión del APK', marker: { icon: LogoAndroid, color: 'var(--success)' } });
  if (photo) out.push({ id: 'photo', at: photo.updatedAt, title: 'Cambiaste la foto de la portada', marker: { icon: Camera, color: 'var(--sw-purple)' } });
  return out.sort((a, b) => new Date(b.at) - new Date(a.at)).slice(0, 4).map((x) => ({ ...x, description: x.description?.length > 96 ? `${x.description.slice(0, 94).trimEnd()}…` : x.description, trailing: fecha(x.at, { day: 'numeric', month: 'short' }) }));
}

function AppCard({ app, play }) {
  const [text, color] = playLine(play);
  const done = playDone(play);
  return (
    <a href={`/apps/#${app.id}/play`} className="pn-card group">
      <div className="flex items-start gap-3">
        <AppIcon app={app} />
        <div className="min-w-0 flex-1">
          <h3 className="truncate font-semibold">{app.name}</h3>
          <p className="line-clamp-2 text-sm text-muted">{app.kind}</p>
        </div>
      </div>
      <div className="mt-auto flex flex-col gap-2.5">
        <Avance done={done} total={PLAY_STEPS.length} label={`Ficha de ${app.name}`} />
        <div className="flex items-center justify-between gap-2">
          <Chip size="sm" variant="soft" color={color}>{text}</Chip>
          <ArrowRight className="size-4 text-muted transition-transform group-hover:translate-x-0.5" aria-hidden />
        </div>
      </div>
    </a>
  );
}

export function Inicio() {
  const d = usePanel();
  const { apps, play, reviews, apk, photo } = d;
  const todo = useMemo(() => todoOf(d), [d]);
  const news = useMemo(() => newsOf(d), [d]);
  const approved = reviews.filter((r) => r.status === 'approved');
  const pending = reviews.filter((r) => r.status === 'pending').length;
  const avg = approved.length ? approved.reduce((s, r) => s + r.rating, 0) / approved.length : 0;
  const started = apps.filter((a) => playStarted(playOf(a.id, play[a.id])));
  const ready = started.filter((a) => playDone(playOf(a.id, play[a.id])) === PLAY_STEPS.length).length;

  return (
    <div className="flex flex-col gap-6">
      <PageHeader title={`${hello()}, Schwarck`} description={todo.length ? `Tienes ${plural(todo.length, 'cosa pendiente', 'cosas pendientes')} en tus apps.` : 'No queda nada pendiente en tus apps.'} />

      <Card className="p-5 sm:p-6">
        <KpiGroup
          items={[
            { label: 'Fichas completas', value: `${ready} de ${started.length}`, sub: 'Listas para Google Play', href: '/apps/' },
            { label: 'Por hacer', value: String(todo.length), sub: todo[0]?.title || 'Todo al día', tone: todo.length ? undefined : 'var(--success)' },
            { label: 'Reseñas de CeroFiao', value: avg ? avg.toLocaleString('es-VE', { maximumFractionDigits: 1 }) : '—', sub: pending ? `${pending} por revisar` : plural(approved.length, 'publicada', 'publicadas'), href: '/apps/#cerofiao/resenas' },
            { label: 'APK de Schwarck Studio', value: apk?.versionName || '—', sub: apk?.releasedAt ? `Desde el ${fecha(apk.releasedAt, { day: 'numeric', month: 'long' })}` : 'Sin publicar', href: '/apps/#studio/apk' },
          ]}
        />
      </Card>

      <section className="flex flex-col gap-3" aria-label="Apps">
        <h2 className="text-lg font-semibold">Tus apps</h2>
        <div className="pn-cards">{apps.map((a) => <AppCard key={a.id} app={a} play={playOf(a.id, play[a.id])} />)}</div>
      </section>

      <div className="pn-pair">
        <Panel title="Lo que te toca" description="Lo más urgente primero" className="h-full">
          {todo.length ? (
            <div className="-mx-2 flex flex-col">
              {todo.slice(0, 5).map((t) => <Fila key={t.id} href={t.href} media={<AppIcon app={t.app} size="sm" />} title={t.title} note={t.note} end={t.doing && <Chip size="sm" variant="soft" color="accent">En curso</Chip>} />)}
            </div>
          ) : <Empty icon={CircleCheck} title="Todo al día" text="Cuando quede algo por hacer en una app, sale aquí." />}
        </Panel>
        <Panel title="Lo último" description="Versiones, novedades y reseñas" className="h-full">
          {news.length ? <Timeline items={news} label="Lo último" /> : <Empty icon={Megaphone} title="Nada todavía" text="Aquí salen las versiones, las novedades y las reseñas." />}
        </Panel>
      </div>

      <div className="pn-pair">
        <a href="/admin/negocio/" className="pn-card pn-card--row group">
          <span className="pn-badge"><Briefcase /></span>
          <span className="min-w-0 flex-1">
            <h3 className="font-semibold">Negocio</h3>
            <p className="text-sm text-muted">Cómo ve el cliente cada factura, cotización, propuesta y recibo.</p>
          </span>
          <span className="flex items-center gap-2"><Chip size="sm" variant="soft"><FileText className="size-3" /><Chip.Label>4 ejemplos</Chip.Label></Chip></span>
        </a>
        <a href="/admin/sitio/" className="pn-card pn-card--row group">
          <span className="pn-badge"><Globe /></span>
          <span className="min-w-0 flex-1">
            <h3 className="font-semibold">Sitio web</h3>
            <p className="text-sm text-muted">Tu foto en la portada y cómo responde cada página.</p>
          </span>
          <Chip size="sm" variant="soft" color={photo ? 'success' : 'warning'}>{photo ? 'Foto puesta' : 'Sin foto'}</Chip>
        </a>
      </div>
    </div>
  );
}
