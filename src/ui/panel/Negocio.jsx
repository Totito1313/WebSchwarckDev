// Panel › Negocio: cómo recibe el cliente cada documento, con ejemplos de verdad de la
// página /documento/ (datos inventados), qué puede hacer en ellos y si el servicio va bien.
import { useCallback, useEffect, useState } from 'react';
import {
  ArrowRotateRight, ArrowUpRightFromSquare, Ban, CalendarXmark, CircleCheck, CircleDollar, Copy, CreditCard, Display, Eye, FileText, Link as LinkIcon, Lock, Paperclip, Pencil, PlugConnection, Printer, Receipt, Smartphone, SquareListUl,
} from '@gravity-ui/icons';
import { Button, Card, Chip, Tabs, Tooltip } from '@heroui/react';
import { SUPABASE_KEY, SUPABASE_URL } from '../../portal/config.js';
import { PageHeader, Panel } from '../kit/parts.jsx';
import { Vista } from './Vista.jsx';

const ADJUNTOS = [Paperclip, 'Abrir los archivos adjuntos', 'Los que añadas al compartirlo.'];
const DOCS = [
  {
    id: 'factura', label: 'Factura', icon: CircleDollar, number: 'FAC-2026-0024',
    lead: 'Lo que debe, hasta cuándo y cómo pagarlo.',
    client: [[CreditCard, 'Pagar en línea', 'Si pusiste un enlace de pago, sale el botón.'], [Copy, 'Copiar tus datos de cobro', 'Cuenta, Pago Móvil o Zelle, con un toque.'], [Printer, 'Imprimirla o guardarla en PDF', 'Con varias páginas si hace falta.'], ADJUNTOS],
    you: 'Ves cuándo la abrió. Al registrar el pago, pasa a pagada en todas partes.',
  },
  {
    id: 'cotizacion', label: 'Cotización', icon: SquareListUl, number: 'COT-2026-0041',
    lead: 'Precios y condiciones, con fecha de validez.',
    client: [[Pencil, 'Aceptarla y firmarla', 'Escribe su nombre o dibuja la firma.'], [Ban, 'Rechazarla', 'Puede decirte el motivo.'], [Printer, 'Imprimirla o guardarla en PDF', 'Con la firma puesta.'], ADJUNTOS],
    you: 'Al aceptarla se queda la firma, la fecha y la hora. En Desktop la conviertes en factura.',
  },
  {
    id: 'propuesta', label: 'Propuesta', icon: FileText, number: 'PRO-2026-0012',
    lead: 'El proyecto contado: objetivos, calendario e inversión.',
    client: [[Eye, 'Leerla como una página', 'Con sus secciones, cifras e imágenes.'], [Pencil, 'Aceptarla y firmarla', 'Igual que una cotización.'], [Ban, 'Rechazarla', 'Con el motivo, si quiere.'], ADJUNTOS],
    you: 'Sabes si la abrió y cuántas veces. Aceptada, puedes crear el proyecto desde Desktop.',
  },
  {
    id: 'recibo', label: 'Recibo', icon: Receipt, number: 'REC-2026-0018',
    lead: 'La confirmación de que su pago llegó.',
    client: [[CircleCheck, 'Ver que el pago llegó', 'Con la forma de pago y lo que queda.'], [Printer, 'Imprimirlo o guardarlo en PDF', 'Para sus cuentas.'], ADJUNTOS],
    you: 'Sale solo al registrar el pago. También queda en el portal del cliente.',
  },
];

const STEPS = [
  ['Lo haces', 'En Desktop o en la app del teléfono, con tus plantillas.'],
  ['Lo mandas', 'Copias el enlace y va por WhatsApp o correo. También sale en su portal.'],
  ['Lo abre', 'En su teléfono o en el ordenador, sin cuenta y sin instalar nada.'],
  ['Te enteras', 'Desktop y el teléfono dicen si lo vio, lo aceptó o lo rechazó.'],
];
const OPTIONS = [
  [Lock, 'Contraseña', 'La pides para abrirlo. Va aparte del enlace.'],
  [CalendarXmark, 'Caducidad', 'El enlace deja de abrir en la fecha que digas.'],
  [Paperclip, 'Archivos adjuntos', 'Se abren desde la misma página.'],
  [Eye, 'Tus visitas no cuentan', 'Abrirlo desde Desktop no se apunta como visita.'],
];
const WHERE = [
  [Display, 'Schwarck Desktop', 'Todo el negocio: clientes, cobros, proyectos, tareas, horas, gastos y marketing.'],
  [Smartphone, 'La app del teléfono', 'Lo del día: cobrar, apuntar gastos y horas, y el portal de cada cliente.'],
  [PlugConnection, 'Conexiones por MCP', 'Otras herramientas leen o apuntan en tu negocio, con el permiso que les des. Se activan en Desktop, en Mi negocio.'],
];

// ── Estado del servicio ──

const CHECKS = [
  ['La página de los documentos', async () => (await fetch('/documento/', { method: 'HEAD', cache: 'no-store' })).ok],
  // Un enlace que no existe: si contesta «no existe», la función está viva.
  ['El servidor que los entrega', async () => {
    const res = await fetch(`${SUPABASE_URL}/functions/v1/public-doc`, { method: 'POST', headers: { 'content-type': 'application/json', apikey: SUPABASE_KEY }, body: JSON.stringify({ token: 'comprobacion-del-panel-0000000000'.slice(0, 32) }) });
    return res.status === 404 || res.status === 410 || res.ok;
  }],
];

function Servicio() {
  const [state, setState] = useState(CHECKS.map(() => null));
  const [busy, setBusy] = useState(false);
  const check = useCallback(async () => {
    setBusy(true);
    const t0 = performance.now();
    const res = await Promise.all(CHECKS.map(async ([, run]) => {
      const ok = await run().catch(() => false);
      return { ok, ms: Math.round(performance.now() - t0) };
    }));
    setState(res);
    setBusy(false);
  }, []);
  useEffect(() => void check(), [check]);
  return (
    <Panel
      title="Estado"
      description="Comprobado ahora mismo"
      className="h-full"
      action={(
        <Tooltip delay={400}>
          <Button isIconOnly size="sm" variant="ghost" aria-label="Volver a comprobar" isPending={busy} onPress={check}><ArrowRotateRight /></Button>
          <Tooltip.Content>Volver a comprobar</Tooltip.Content>
        </Tooltip>
      )}
    >
      <ul className="flex flex-col gap-4">
        {CHECKS.map(([label], i) => {
          const s = state[i];
          return (
            <li key={label} className="flex items-center justify-between gap-3">
              <span className="min-w-0">
                <b className="block text-sm font-medium">{label}</b>
                <small className="text-muted">{s ? (s.ok ? `Contesta en ${s.ms} ms` : 'No contesta') : 'Comprobando'}</small>
              </span>
              <Chip size="sm" variant="soft" color={!s ? 'default' : s.ok ? 'success' : 'danger'}>{!s ? '…' : s.ok ? 'En línea' : 'Caído'}</Chip>
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}

const Punto = ({ icon: Icon, title, text }) => (
  <li className="flex gap-3">
    <span className="pn-badge pn-badge--sm"><Icon /></span>
    <span className="min-w-0">
      <b className="block text-sm font-medium">{title}</b>
      <small className="block text-sm text-muted">{text}</small>
    </span>
  </li>
);

export function Negocio() {
  const [tab, setTab] = useState('factura');
  const doc = DOCS.find((d) => d.id === tab);
  return (
    <div className="flex flex-col gap-6">
      <PageHeader title="Negocio" description="Se trabaja en Desktop y en el teléfono. Aquí ves lo que le llega al cliente cuando abre un enlace." />

      <section className="flex flex-col gap-4" aria-label="Documentos en línea">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <Tabs selectedKey={tab} onSelectionChange={(k) => setTab(String(k))}>
            <Tabs.ListContainer>
              <Tabs.List aria-label="Tipo de documento">
                {DOCS.map(({ id, label, icon: Icon }) => (
                  <Tabs.Tab key={id} id={id}>
                    <Icon className="mr-1.5 size-4" />
                    {label}
                    <Tabs.Indicator />
                  </Tabs.Tab>
                ))}
              </Tabs.List>
            </Tabs.ListContainer>
          </Tabs>
          <Button size="sm" variant="secondary" onPress={() => open(`/documento/#ejemplo-${doc.id}`, '_blank', 'noopener')}>
            <ArrowUpRightFromSquare />
            Abrir como cliente
          </Button>
        </div>
        <div className="pn-pair pn-pair--doc">
          <Vista src={`/documento/#ejemplo-${doc.id}`} title={`Ejemplo de ${doc.label.toLowerCase()}`} height={580} themed bar={<span className="flex min-w-0 items-center gap-2 text-sm text-muted"><LinkIcon className="size-4 shrink-0" /><span className="truncate">schwarckdev.com/documento/ · {doc.number}, de ejemplo</span></span>} />
          <Card className="h-full gap-6">
            <Card.Header>
              <Card.Title>{doc.label}</Card.Title>
              <Card.Description>{doc.lead}</Card.Description>
            </Card.Header>
            <div className="flex flex-col gap-4">
              <p className="sw-eyebrow">Qué puede hacer el cliente</p>
              <ul className="flex flex-col gap-4">{doc.client.map(([I, t, x]) => <Punto key={t} icon={I} title={t} text={x} />)}</ul>
            </div>
            <div className="mt-auto flex flex-col gap-2 rounded-2xl bg-surface-secondary p-4">
              <p className="sw-eyebrow">Qué ves tú</p>
              <p className="text-sm">{doc.you}</p>
            </div>
          </Card>
        </div>
        <p className="text-sm text-muted">El ejemplo funciona de verdad: puedes firmarlo o rechazarlo y no se guarda nada.</p>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="text-lg font-semibold">De tu mesa a la del cliente</h2>
        <ol className="pn-flow">
          {STEPS.map(([title, text], i) => (
            <li key={title} className="pn-card">
              <span className="pn-num">{i + 1}</span>
              <b>{title}</b>
              <p className="text-sm text-muted">{text}</p>
            </li>
          ))}
        </ol>
      </section>

      <div className="pn-pair pn-pair--wide">
        <Panel title="Lo que puedes poner en cada enlace" description="Al compartirlo desde Desktop" className="h-full">
          <ul className="grid gap-5 sm:grid-cols-2">{OPTIONS.map(([I, t, x]) => <Punto key={t} icon={I} title={t} text={x} />)}</ul>
        </Panel>
        <Servicio />
      </div>

      <section className="flex flex-col gap-3">
        <h2 className="text-lg font-semibold">Dónde se trabaja</h2>
        <div className="pn-cards">
          {WHERE.map(([Icon, title, text]) => (
            <div key={title} className="pn-card">
              <span className="pn-badge"><Icon /></span>
              <div>
                <h3 className="font-semibold">{title}</h3>
                <p className="text-sm text-muted">{text}</p>
              </div>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
