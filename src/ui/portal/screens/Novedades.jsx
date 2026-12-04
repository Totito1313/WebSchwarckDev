// Centro de avisos del cliente (la campana): reúne lo urgente (facturas, firmas,
// peticiones con fecha límite, reuniones próximas), lo pendiente (piezas por aprobar,
// mensajes) y las novedades recientes, junto al estado del modo «No molestar / Turno».
import { useState } from 'react';
import { BellSlash, Check } from '@gravity-ui/icons';
import { Button } from '@heroui/react';
import { todayKey } from '../../../portal/kit.js';
import { can, nextMeeting, pendingDocs, pendingTasks, toReview, unread } from '../../../portal/state.js';
import { markSeen, usePortal } from '../store.js';
import { Hoja } from '../ui.jsx';
import { FeedRow } from './Inicio.jsx';
import { DndBanner, PushCard } from './Perfil.jsx';

function buildUrgentCards() {
  const today = todayKey();
  const out = [];
  for (const d of pendingDocs()) {
    const overdue = d.type === 'invoice' && d.due_date && d.due_date < today;
    const sign = d.type === 'quote' || d.type === 'proposal';
    out.push({
      id: `doc-${d.id}`,
      urgency: overdue || sign ? 'urgent' : 'today',
      label: sign ? 'Por firmar' : overdue ? 'Factura vencida' : 'Factura pendiente',
      title: d.title || d.number || 'Documento',
      body: d.due_date ? `Vence: ${d.due_date}` : null,
      ico: 'file',
      color: overdue ? 'var(--danger)' : 'var(--warning)',
      go: '#/recursos',
      at: d.due_date ? `${d.due_date}T12:00:00` : d.issue_date || new Date().toISOString(),
    });
  }
  if (can('tasks.view')) {
    for (const t of pendingTasks()) {
      const urgent = t.priority === 'high' || (t.due_date && t.due_date <= today);
      out.push({
        id: `task-${t.id}`,
        urgency: urgent ? 'urgent' : 'today',
        label: t.priority === 'high' ? 'Petición urgente' : t.due_date && t.due_date < today ? 'Petición vencida' : 'Te pedimos',
        title: t.title,
        body: t.due_date ? `Para el ${t.due_date}` : t.description,
        ico: 'inbox',
        color: urgent ? 'var(--danger)' : 'var(--warning)',
        go: '#/peticiones',
        at: t.created_at || new Date().toISOString(),
      });
    }
  }
  if (can('content.view') && can('content.approve')) {
    for (const c of toReview()) {
      out.push({
        id: `rev-${c.id}`,
        urgency: 'today',
        label: 'Por aprobar',
        title: c.title,
        body: c.date ? `Programada: ${c.date}` : null,
        ico: 'sparkles',
        color: 'var(--accent)',
        go: `#/marketing/pieza/${c.id}`,
        at: c.created_at || new Date().toISOString(),
      });
    }
  }
  const mt = nextMeeting();
  if (mt?.starts_at && Date.parse(mt.starts_at) - Date.now() <= 48 * 3_600_000) {
    out.push({
      id: `meet-${mt.id}`,
      urgency: 'urgent',
      label: 'Reunión próxima',
      title: mt.topic,
      ico: 'calendar',
      color: 'var(--success)',
      go: '#/reuniones',
      at: mt.starts_at,
    });
  }
  return out;
}

export function NovedadesHoja({ onClose }) {
  usePortal();
  const [recent] = useState(() => unread());
  const [busy, setBusy] = useState(false);
  const actions = buildUrgentCards();
  const urgent = actions.filter((x) => x.urgency === 'urgent');
  const pending = actions.filter((x) => x.urgency === 'today');
  const total = urgent.length + pending.length + recent.length;

  return (
    <Hoja
      eyebrow="Centro de avisos"
      title="Notificaciones"
      subtitle={total ? `${total} ${total === 1 ? 'aviso' : 'avisos'}${urgent.length ? ` · ${urgent.length} ${urgent.length === 1 ? 'urgente' : 'urgentes'}` : ''}` : 'Estás al día'}
      onClose={onClose}
      footer={
        recent.length > 0 &&
        ((close) => (
          <Button
            isPending={busy}
            onPress={async () => {
              setBusy(true);
              await markSeen();
              setBusy(false);
              close();
            }}
          >
            <Check />
            Marcar como visto
          </Button>
        ))
      }
    >
      {(close) => (
        <div
          className="flex flex-col gap-3.5"
          onClickCapture={(e) => {
            const a = e.target.closest?.('a[href^="#/"]');
            if (!a) return;
            e.preventDefault();
            close(a.getAttribute('href'));
          }}
        >
          <DndBanner onOpenSettings={() => close('#/perfil')} />
          <PushCard />

          {urgent.length > 0 && (
            <section className="flex flex-col gap-1">
              <p className="flex items-center gap-1.5 px-1 text-[11px] font-semibold uppercase tracking-wider text-muted">
                <span className="size-2 rounded-full bg-danger" aria-hidden />
                Urgente · {urgent.length}
              </p>
              <ul className="flex flex-col">
                {urgent.map((item) => (
                  <li key={item.id}>
                    <FeedRow item={item} />
                  </li>
                ))}
              </ul>
            </section>
          )}

          {pending.length > 0 && (
            <section className="flex flex-col gap-1">
              <p className="flex items-center gap-1.5 px-1 text-[11px] font-semibold uppercase tracking-wider text-muted">
                <span className="size-2 rounded-full bg-warning" aria-hidden />
                Hoy y pendiente · {pending.length}
              </p>
              <ul className="flex flex-col">
                {pending.map((item) => (
                  <li key={item.id}>
                    <FeedRow item={item} />
                  </li>
                ))}
              </ul>
            </section>
          )}

          {recent.length > 0 && (
            <section className="flex flex-col gap-1">
              <p className="flex items-center gap-1.5 px-1 text-[11px] font-semibold uppercase tracking-wider text-muted">
                <span className="size-2 rounded-full bg-muted" aria-hidden />
                Actividad reciente · {recent.length}
              </p>
              <ul className="flex flex-col">
                {recent.slice(0, 40).map((item) => (
                  <li key={item.id}>
                    <FeedRow item={item} />
                  </li>
                ))}
              </ul>
            </section>
          )}

          {total === 0 && (
            <div className="flex flex-col items-center gap-2 py-8 text-center">
              <BellSlash className="size-7 text-muted" />
              <p className="font-medium">Todo al día</p>
              <p className="max-w-xs text-sm text-muted">Te avisaremos aquí de cada avance, petición, documento o publicación para revisar.</p>
            </div>
          )}
        </div>
      )}
    </Hoja>
  );
}
