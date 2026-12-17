// Panel › Apps › Reseñas de CeroFiao: se revisan antes de salir en la página.
import { useState } from 'react';
import { ArrowUpRightFromSquare, Check, Star, StarFill, TrashBin, Xmark } from '@gravity-ui/icons';
import { Button, Card, Tabs } from '@heroui/react';
import { ConfirmDialog } from '../kit/fields.jsx';
import { Empty, Person } from '../kit/parts.jsx';
import { usePanel } from './datos.jsx';
import { fecha } from './piezas.jsx';

const FILTERS = [
  ['pending', 'Por revisar', 'No hay reseñas por revisar', 'Las nuevas llegan aquí. Si en 60 días no se revisan, se borran solas.'],
  ['approved', 'Publicadas', 'Todavía no hay ninguna publicada', 'Las que apruebes salen en la página de CeroFiao.'],
  ['rejected', 'Rechazadas', 'No hay reseñas rechazadas', 'Se borran solas a los 30 días.'],
];

const Estrellas = ({ n }) => (
  <span className="flex gap-0.5" role="img" aria-label={`${n} de 5`}>
    {[1, 2, 3, 4, 5].map((i) => (i <= n ? <StarFill key={i} className="size-3.5 text-warning" /> : <Star key={i} className="size-3.5 text-muted" />))}
  </span>
);

export function AppResenas() {
  const { reviews, setReview, deleteReview } = usePanel();
  const [tab, setTab] = useState(() => (reviews.some((r) => r.status === 'pending') ? 'pending' : 'approved'));
  const [busy, setBusy] = useState('');
  const [drop, setDrop] = useState(null);
  const act = async (id, work) => {
    setBusy(id);
    await work;
    setBusy('');
  };
  const count = (s) => reviews.filter((r) => r.status === s).length;
  return (
    <Tabs selectedKey={tab} onSelectionChange={(k) => setTab(String(k))} className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Tabs.ListContainer>
          <Tabs.List aria-label="Reseñas">
            {FILTERS.map(([id, label]) => (
              <Tabs.Tab key={id} id={id}>
                {label} · {count(id)}
                <Tabs.Indicator />
              </Tabs.Tab>
            ))}
          </Tabs.List>
        </Tabs.ListContainer>
        <Button size="sm" variant="secondary" onPress={() => open('/cerofiao/#resenas', '_blank', 'noopener')}>
          <ArrowUpRightFromSquare />
          Ver en la página
        </Button>
      </div>
      {FILTERS.map(([id, , none, hint]) => {
        const list = reviews.filter((r) => r.status === id);
        return (
          <Tabs.Panel key={id} id={id}>
            {!list.length && <Empty icon={Star} title={none} text={hint} />}
            <div className="pn-cards pn-cards--wide">
              {list.map((r) => (
                <Card key={r.id} className="h-full gap-3">
                  <div className="flex items-center gap-3">
                    <Person name={r.name} size="md" />
                    <div className="min-w-0 flex-1">
                      <b className="block truncate">{r.name}</b>
                      <small className="text-muted">{fecha(r.createdAt, { day: 'numeric', month: 'short', hour: 'numeric', minute: '2-digit' })}</small>
                    </div>
                    <Estrellas n={r.rating} />
                  </div>
                  <p className="whitespace-pre-line text-sm">{r.text}</p>
                  <div className="mt-auto flex flex-wrap gap-2 pt-1">
                    {id !== 'approved' && <Button size="sm" isPending={busy === r.id} onPress={() => act(r.id, setReview(r.id, 'approved'))}><Check />Publicar</Button>}
                    {id !== 'rejected' && <Button size="sm" variant="secondary" isDisabled={busy === r.id} onPress={() => act(r.id, setReview(r.id, 'rejected'))}><Xmark />{id === 'approved' ? 'Retirar' : 'Rechazar'}</Button>}
                    <Button size="sm" variant="ghost" isIconOnly className="ml-auto" aria-label={`Eliminar la reseña de ${r.name}`} isDisabled={busy === r.id} onPress={() => setDrop(r)}><TrashBin /></Button>
                  </div>
                </Card>
              ))}
            </div>
          </Tabs.Panel>
        );
      })}
      <ConfirmDialog open={Boolean(drop)} title={`Eliminar la reseña de ${drop?.name || ''}`} text="Se borra para siempre, también de la página si estaba publicada." onClose={() => setDrop(null)} onConfirm={() => deleteReview(drop.id)} />
    </Tabs>
  );
}
