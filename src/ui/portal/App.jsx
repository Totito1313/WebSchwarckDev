// Portal nuevo (/cliente-nuevo/): la app del cliente rehecha con HeroUI. Usa la
// misma cuenta y los mismos datos que /cliente/ (Supabase, con sus reglas y
// permisos), y /cliente-nuevo/?demo enseña la demostración (?demo=estudio, la del
// estudio). Con la cuenta de Schwarck entra en modo estudio (estudio/): su Inicio, la
// bandeja «Para revisar», «Hoy en todos» y el botón «+» para crear y editar lo de cada
// portal. Los portales, accesos, permisos e identidad siguen en Negocio › Portal de clientes.
//
// Algunas rutas se abren como hojas encima de la pantalla en la que se estaba
// (OVERLAYS en store.js): una conversación, Enviar, Buscar, Novedades, Valorar y, al
// estudio, Para revisar y Hoy en todos.
import { useEffect, useRef, useState } from 'react';
import { ArrowRightFromSquare, Bell, BellSlash, Briefcase, ChartColumn, ChevronDown, CircleExclamation, Comments, Folder, Gear, House, ListTimeline, Magnifier, Moon, PaperPlane, Sun, Tray } from '@gravity-ui/icons';
import { Alert, Avatar, Button, Chip, Description, Dropdown, FieldError, Form, Input, Label, TextField, Tooltip, useTheme } from '@heroui/react';
import { Loader, ShimmerText } from '../pro/index.js';
import { Empty } from '../kit/parts.jsx';
import { app, can, pendingTasks, toReview, unread, urlOf } from '../../portal/state.js';
import { currentPortalDnd, getDndStatus } from '../../portal/dnd.js';
import { OVERLAYS, openPortal, useBoot, usePortal, useRoute } from './store.js';
import { ensurePush } from './push.js';
import { PortalLogo } from './ui.jsx';
import { Inicio } from './screens/Inicio.jsx';
import { Cronologia } from './screens/Cronologia.jsx';
import { Marketing } from './screens/Marketing.jsx';
import { Peticiones, Recursos } from './screens/Resto.jsx';
import { Perfil } from './screens/Perfil.jsx';
import { Proyecto } from './screens/Proyecto.jsx';
import { Reuniones } from './screens/Reuniones.jsx';
import { Informe } from './screens/Informe.jsx';
import { HiloHoja } from './screens/Hilo.jsx';
import { EnviarHoja } from './screens/Enviar.jsx';
import { BuscarHoja } from './screens/Buscar.jsx';
import { NovedadesHoja } from './screens/Novedades.jsx';
import { ValorarHoja } from './screens/Valoracion.jsx';
import { CrearBoton, InicioEstudio, RevisarHoja, TodosHoja } from './estudio/Estudio.jsx';
import { Editores } from './estudio/Editores.jsx';

const TABS = [
  { id: 'inicio', label: 'Inicio', icon: House, href: '#/' },
  { id: 'cronologia', label: 'Cronología', icon: ListTimeline, href: '#/cronologia', perm: 'cronologia' },
  { id: 'marketing', label: 'Marketing', icon: ChartColumn, href: '#/marketing', perms: ['calendario', 'rendimiento', 'leads'] },
  { id: 'recursos', label: 'Recursos', icon: Folder, href: '#/recursos', perms: ['recursos', 'docs.view'] },
  { id: 'peticiones', label: 'Peticiones', icon: Tray, href: '#/peticiones', perm: 'peticiones' },
];
const visible = (t) => app.studio || (t.perm ? can(t.perm) : t.perms ? t.perms.some((p) => can(p)) : true);

function Login({ onSignIn }) {
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  return (
    <main className="relative isolate flex min-h-dvh items-center justify-center overflow-hidden p-4">
      <div className="sw-sky" aria-hidden>
        <i />
        <i />
        <i />
      </div>
      <div className="w-full max-w-sm rounded-[1.9rem] bg-surface-secondary p-1.5 shadow-[var(--overlay-shadow)]">
        <div className="flex flex-col gap-5 rounded-[1.5rem] bg-surface p-6 shadow-[var(--surface-shadow)]">
          <div className="flex items-center gap-3">
            <img src="/favicon.svg" alt="" width="44" height="44" />
            <div>
              <p className="sw-eyebrow">Portal de clientes</p>
              <h1 className="text-2xl font-semibold tracking-tight">Tu proyecto</h1>
            </div>
          </div>
          <p className="text-sm text-muted">Entra con el correo y la contraseña que te dio Schwarck.</p>
          <Form
            className="flex flex-col gap-4"
            onSubmit={async (e) => {
              e.preventDefault();
              setBusy(true);
              setError('');
              try {
                await onSignIn(email.trim(), password);
              } catch (err) {
                setError(err.message);
                setPassword('');
              } finally {
                setBusy(false);
              }
            }}
          >
            <TextField type="email" isRequired value={email} onChange={setEmail} autoComplete="username">
              <Label>Correo</Label>
              <Input inputMode="email" placeholder="tu@correo.com" />
              <FieldError>Escribe tu correo.</FieldError>
            </TextField>
            <TextField type="password" isRequired value={password} onChange={setPassword} isInvalid={Boolean(error)} autoComplete="current-password">
              <Label>Contraseña</Label>
              <Input />
              <FieldError>{error || 'Escribe tu contraseña.'}</FieldError>
            </TextField>
            <Button type="submit" size="lg" isPending={busy} className="w-full">
              {busy ? 'Entrando…' : 'Entrar'}
            </Button>
          </Form>
          <p className="text-xs text-muted">
            ¿Olvidaste la contraseña? Pídele una nueva a Schwarck: te la cambia al momento.{' '}
            <a href="?demo" className="font-medium text-foreground underline underline-offset-2">
              Ver demostración
            </a>
            .
          </p>
        </div>
      </div>
    </main>
  );
}

function Screen({ route, onSignOut }) {
  const [section = '', a, b] = route;
  switch (section) {
    case 'cronologia':
      return <Cronologia filter={a} />;
    case 'marketing':
      return <Marketing tab={a} arg={b} />;
    case 'calendario':
      return <Marketing tab="calendario" arg={a} />;
    case 'recursos':
    case 'documentos':
      return <Recursos />;
    case 'peticiones':
    case 'tareas':
      return <Peticiones tab={a} />;
    case 'perfil':
      return <Perfil onSignOut={onSignOut} />;
    case 'proyecto':
      return <Proyecto />;
    case 'reuniones':
      return <Reuniones action={a} />;
    case 'informe':
      return <Informe month={a} />;
    case '':
    case 'inicio':
      return app.studio ? <InicioEstudio /> : <Inicio />;
    default:
      return <Empty title="Esto no existe" text="El enlace no lleva a ninguna parte de tu proyecto." action={<Button onPress={() => (location.hash = '#/')}>Ir a Inicio</Button>} />;
  }
}

/** Lo que se abre encima (como hoja), según la ruta. */
function Overlay({ route, onClose }) {
  const [section, a, b] = route;
  if (section === 'chat') return <HiloHoja key={`portal:${app.client?.id}`} target="portal" id={app.client?.id} onClose={onClose} />;
  if (section === 'hilo' && a && b) return <HiloHoja key={`${a}:${b}`} target={a} id={b} onClose={onClose} />;
  if (section === 'enviar') return <EnviarHoja key={a || 'nuevo'} taskId={a} onClose={onClose} />;
  if (section === 'buscar') return <BuscarHoja onClose={onClose} />;
  if (section === 'novedades') return <NovedadesHoja onClose={onClose} />;
  if (section === 'valorar') return <ValorarHoja preset={a} onClose={onClose} />;
  if (section === 'revisar' && app.studio) return <RevisarHoja onClose={onClose} />;
  if (section === 'todos' && app.studio) return <TodosHoja onClose={onClose} />;
  return null;
}

/** true al bajar por la página (la cabecera se esconde); false al subir o arriba del todo. */
function useHideOnScroll() {
  const [hidden, setHidden] = useState(false);
  useEffect(() => {
    let last = scrollY;
    let ticking = false;
    const onScroll = () => {
      if (ticking) return;
      ticking = true;
      requestAnimationFrame(() => {
        const y = scrollY;
        if (y < 60) setHidden(false);
        else if (y - last > 6) setHidden(true);
        else if (last - y > 6) setHidden(false);
        last = y;
        ticking = false;
      });
    };
    addEventListener('scroll', onScroll, { passive: true });
    return () => removeEventListener('scroll', onScroll);
  }, []);
  return hidden;
}

const SECTION_TITLE = { revisar: 'Para revisar', todos: 'Hoy en todos', inicio: 'Inicio', cronologia: 'Cronología', marketing: 'Marketing', recursos: 'Recursos', peticiones: 'Peticiones', perfil: 'Tu perfil', proyecto: 'Proyecto', reuniones: 'Reuniones', informe: 'Informe del mes' };

function Shell({ onSignOut, demo }) {
  const [, v] = usePortal();
  const route = useRoute();
  const hidden = useHideOnScroll();
  const { resolvedTheme, setTheme } = useTheme('system');
  // Con una hoja abierta, debajo sigue la pantalla de antes (o Inicio si se entró por el enlace).
  const overlay = OVERLAYS.has(route[0]);
  const base = useRef(overlay ? ['inicio'] : route);
  const fromApp = useRef(false);
  if (!overlay) base.current = route;
  const under = overlay ? base.current : route;
  const closeOverlay = (to) => {
    if (to) location.replace(to);
    else if (fromApp.current) history.back();
    else location.replace(`#/${base.current.join('/')}`);
  };
  useEffect(() => {
    if (!overlay) fromApp.current = true;
  }, [overlay]);
  // «/» o ⌘K / Ctrl+K: buscar (si no se está escribiendo ni hay una ventana abierta).
  useEffect(() => {
    const onKey = (e) => {
      if (document.querySelector('[role=dialog]')) return;
      const typing = /^(input|textarea|select)$/i.test(document.activeElement?.tagName || '') || document.activeElement?.isContentEditable;
      if ((e.key === 'k' && (e.metaKey || e.ctrlKey)) || (e.key === '/' && !typing)) {
        e.preventDefault();
        location.hash = '#/buscar';
      }
    };
    addEventListener('keydown', onKey);
    return () => removeEventListener('keydown', onKey);
  }, []);
  useEffect(() => {
    ensurePush();
  }, []);
  const section = under[0] || 'inicio';
  const tab = { calendario: 'marketing', documentos: 'recursos', tareas: 'peticiones' }[section] || section;
  const tabs = TABS.filter(visible);
  const at = tabs.findIndex((t) => t.id === tab);
  const badge = { inicio: unread().length, marketing: toReview().length, peticiones: pendingTasks().length };
  const others = app.portals.filter((p) => p.client.id !== app.client.id);
  const localNews = unread().length;
  const news = app.studio
    ? Math.max(
        localNews,
        app.portals.reduce((s, p) => s + (p.client.archived ? 0 : p.client.id === app.client.id ? Math.max(p.alerts || 0, localNews) : p.alerts || 0), 0),
      )
    : localNews;
  const dndStatus = getDndStatus(currentPortalDnd(app));
  const showSend = !app.studio && can('send') && !overlay && !['pieza', 'pedir'].includes(route[1]);
  const showStudioCreate = app.studio && !overlay && route[1] !== 'pieza';

  return (
    <div className="min-h-dvh pb-24" data-v={v}>
      {/* Cabecera flotante: proyecto, buscador, novedades y perfil. Se esconde al bajar. */}
      <header className={`fixed inset-x-0 top-0 z-30 px-2.5 pt-[max(8px,env(safe-area-inset-top))] transition-transform duration-300 ease-out focus-within:translate-y-0 motion-reduce:transition-none print:hidden sm:px-4 ${hidden ? '-translate-y-[130%]' : ''}`}>
        <div className="sw-glass mx-auto flex max-w-3xl items-center gap-1 rounded-full p-1.5 shadow-[var(--overlay-shadow)]">
          <Dropdown>
            <Button variant="ghost" className="h-auto min-w-0 gap-2 rounded-full py-1 ps-1 pe-2.5" aria-label={others.length ? 'Cambiar de proyecto' : app.client.name}>
              <PortalLogo client={app.client} />
              <span className="flex min-w-0 flex-col items-start leading-tight">
                <span className="max-w-[40vw] truncate text-sm font-semibold sm:max-w-xs">{app.client.name}</span>
                <span className="text-[11px] text-muted">{app.studio ? `Estudio · ${SECTION_TITLE[tab] || 'Portal'}` : SECTION_TITLE[tab] || 'Tu proyecto'}</span>
              </span>
              {others.length > 0 && <ChevronDown className="size-3.5 shrink-0 text-muted" />}
            </Button>
            <Dropdown.Popover placement="bottom start" className="min-w-64">
              <Dropdown.Menu
                aria-label="Proyectos"
                selectionMode="single"
                selectedKeys={new Set([app.client.id])}
                onAction={(id) => id !== app.client.id && openPortal(app.portals.find((p) => p.client.id === id))}
              >
                {app.portals.map((p) => (
                  <Dropdown.Item key={p.client.id} id={p.client.id} textValue={p.client.name}>
                    <PortalLogo client={p.client} />
                    <Label className={p.client.archived ? 'text-muted' : ''}>{p.client.name}</Label>
                    {app.studio && p.alerts > 0 && (
                      <span className="ms-auto flex min-w-5 items-center justify-center rounded-full bg-danger px-1 text-[10px] font-semibold leading-5 text-danger-foreground">{p.alerts}</span>
                    )}
                    <Dropdown.ItemIndicator />
                  </Dropdown.Item>
                ))}
              </Dropdown.Menu>
            </Dropdown.Popover>
          </Dropdown>
          <span className="flex-1" />
          {demo && (
            <Chip size="sm" variant="soft" color="warning" className="hidden sm:inline-flex">
              Demo
            </Chip>
          )}
          <Tooltip delay={400}>
            <Button isIconOnly size="sm" variant="ghost" className="rounded-full text-muted" aria-label="Chat directo" onPress={() => (location.hash = '#/chat')}>
              <Comments className="size-[18px]" />
            </Button>
            <Tooltip.Content>Chat directo</Tooltip.Content>
          </Tooltip>
          <Tooltip delay={400}>
            <Button isIconOnly size="sm" variant="ghost" className="rounded-full text-muted" aria-label="Buscar" onPress={() => (location.hash = '#/buscar')}>
              <Magnifier className="size-[18px]" />
            </Button>
            <Tooltip.Content>Buscar · /</Tooltip.Content>
          </Tooltip>
          {app.studio && app.portals.length > 1 && (
            <Tooltip delay={400}>
              <Button isIconOnly size="sm" variant="ghost" className="rounded-full text-muted" aria-label="Hoy en todos tus clientes" onPress={() => (location.hash = '#/todos')}>
                <Sun className="size-[18px]" />
              </Button>
              <Tooltip.Content>Hoy en todos tus clientes</Tooltip.Content>
            </Tooltip>
          )}
          <Tooltip delay={400}>
            <a
              href={app.studio ? '#/revisar' : '#/novedades'}
              aria-label={
                dndStatus.active
                  ? `No molestar (${dndStatus.summary})${news ? ` · ${news} pendientes` : ''}`
                  : app.studio
                    ? news
                      ? `${news} para revisar`
                      : 'Para revisar'
                    : news
                      ? `${news} novedades`
                      : 'Novedades'
              }
              className={`relative flex size-9 items-center justify-center rounded-full outline-none transition-colors hover:bg-default focus-visible:ring-2 focus-visible:ring-focus ${dndStatus.active ? 'text-warning' : 'text-muted hover:text-foreground'}`}
            >
              {dndStatus.active ? <BellSlash className="size-[18px]" /> : <Bell className="size-[18px]" />}
              {news > 0 && (
                <span className={`absolute end-1 top-1 flex min-w-4 items-center justify-center rounded-full px-1 text-[9px] font-semibold leading-4 ${dndStatus.active ? 'bg-warning text-warning-foreground' : 'bg-danger text-danger-foreground'}`}>
                  {news > 99 ? '99+' : news}
                </span>
              )}
            </a>
            <Tooltip.Content>{dndStatus.active ? dndStatus.summary : app.studio ? 'Bandeja unificada' : 'Centro de avisos'}</Tooltip.Content>
          </Tooltip>
          <Dropdown>
            <Button isIconOnly size="sm" variant="ghost" className="rounded-full" aria-label="Tu perfil">
              <Avatar size="sm" color="accent" variant="soft">
                {urlOf(app.member?.avatar_path) && <Avatar.Image alt="" src={urlOf(app.member.avatar_path)} />}
                <Avatar.Fallback>{(app.member?.name || app.user?.email || '?').slice(0, 1).toUpperCase()}</Avatar.Fallback>
              </Avatar>
            </Button>
            <Dropdown.Popover placement="bottom end" className="min-w-60">
              <Dropdown.Menu
                aria-label="Tu cuenta"
                onAction={(k) => {
                  if (k === 'perfil') location.hash = '#/perfil';
                  if (k === 'theme') setTheme(resolvedTheme === 'dark' ? 'light' : 'dark');
                  if (k === 'negocio') window.open('/admin/negocio/#/portal/clientes', '_blank', 'noopener,noreferrer');
                  if (k === 'out') onSignOut();
                }}
              >
                <Dropdown.Item id="perfil" textValue="Perfil y ajustes">
                  <Gear className="size-4 text-muted" />
                  <div className="flex flex-col">
                    <Label>Perfil y ajustes</Label>
                    <Description>{app.member?.name || app.user?.email}</Description>
                  </div>
                </Dropdown.Item>
                <Dropdown.Item id="theme" textValue="Cambiar tema">
                  {resolvedTheme === 'dark' ? <Sun className="size-4 text-muted" /> : <Moon className="size-4 text-muted" />}
                  <Label>{resolvedTheme === 'dark' ? 'Modo claro' : 'Modo oscuro'}</Label>
                </Dropdown.Item>
                {app.studio && (
                  <Dropdown.Item id="negocio" textValue="Portales y accesos">
                    <Briefcase className="size-4 text-muted" />
                    <div className="flex flex-col">
                      <Label>Portales y accesos</Label>
                      <Description>En Negocio: crear portales, cuentas y permisos</Description>
                    </div>
                  </Dropdown.Item>
                )}
                <Dropdown.Item id="out" textValue="Salir" variant="danger">
                  <ArrowRightFromSquare className="size-4" />
                  <Label>Salir</Label>
                </Dropdown.Item>
              </Dropdown.Menu>
            </Dropdown.Popover>
          </Dropdown>
        </div>
      </header>

      <main className="mx-auto w-full max-w-3xl px-3.5 pb-6 pt-[calc(4.75rem+env(safe-area-inset-top))] print:max-w-none print:p-0 sm:px-4">
        <Screen route={under} onSignOut={onSignOut} />
      </main>
      {overlay && <Overlay route={route} onClose={closeOverlay} />}

      <Editores />

      {/* Dock inferior integrado: pestañas deslizantes + botón de acción (sin tapar tarjetas). */}
      <nav aria-label="Secciones" className="pointer-events-none fixed inset-x-0 bottom-0 z-30 flex items-center justify-center gap-1.5 px-2 pb-[max(10px,env(safe-area-inset-bottom))] print:hidden sm:gap-2 sm:px-4">
        <ul className="sw-glass pointer-events-auto relative flex min-w-0 flex-1 max-w-md items-stretch rounded-full p-1 shadow-[var(--overlay-shadow)] sm:p-1.5">
          {at >= 0 && (
            <span
              aria-hidden
              className="absolute inset-y-1 start-1 rounded-full bg-foreground transition-transform duration-300 ease-out motion-reduce:transition-none sm:inset-y-1.5 sm:start-1.5"
              style={{ width: `calc((100% - 0.5rem) / ${tabs.length})`, transform: `translateX(${at * 100}%)` }}
            />
          )}
          {tabs.map(({ id, label, icon: Icon, href }) => {
            const on = tab === id;
            const n = badge[id] || 0;
            return (
              <li key={id} className="relative z-[1] min-w-0 flex-1">
                <a
                  href={href}
                  aria-current={on ? 'page' : undefined}
                  className={`relative flex flex-col items-center justify-center gap-0.5 rounded-full px-0.5 py-1.5 text-[9.5px] font-medium leading-tight tracking-[-0.015em] outline-none transition-colors duration-200 focus-visible:ring-2 focus-visible:ring-focus active:scale-95 sm:px-1 sm:text-[10px] sm:tracking-normal ${
                    on ? 'text-background' : 'text-muted hover:text-foreground'
                  }`}
                >
                  <Icon className={`size-[18px] transition-transform duration-200 sm:size-[19px] ${on ? 'scale-105' : ''}`} />
                  <span className="max-w-full truncate">{label}</span>
                  {n > 0 && !on && (
                    <span className="absolute end-[14%] top-0.5 flex min-w-4 items-center justify-center rounded-full bg-danger px-1 text-[9px] font-semibold leading-4 text-danger-foreground">
                      {n > 9 ? '9+' : n}
                    </span>
                  )}
                </a>
              </li>
            );
          })}
        </ul>
        {showStudioCreate && <CrearBoton inline />}
        {showSend && (
          <a
            href="#/enviar"
            aria-label="Enviar a Schwarck"
            className="pointer-events-auto flex size-12 shrink-0 items-center justify-center rounded-full bg-accent text-accent-foreground shadow-[var(--overlay-shadow)] outline-none transition-transform hover:scale-105 focus-visible:ring-2 focus-visible:ring-focus active:scale-95"
          >
            <PaperPlane className="size-5" />
          </a>
        )}
      </nav>
    </div>
  );
}

export function PortalApp() {
  const { phase, message, signIn, signOut, demo } = useBoot();
  if (phase === 'booting')
    return (
      <main className="flex min-h-dvh flex-col items-center justify-center gap-3">
        <img src="/favicon.svg" alt="" width="52" height="52" />
        <Loader variant="dots" label="Cargando tu app" />
        <ShimmerText className="text-sm font-medium">Cargando tu app…</ShimmerText>
      </main>
    );
  if (phase === 'login') return <Login onSignIn={signIn} />;
  if (phase === 'empty' || phase === 'error')
    return (
      <main className="flex min-h-dvh items-center justify-center p-4">
        <div className="flex max-w-sm flex-col gap-4">
          <Alert status={phase === 'error' ? 'danger' : 'warning'}>
            <Alert.Indicator>
              <CircleExclamation />
            </Alert.Indicator>
            <Alert.Content>
              <Alert.Title>{phase === 'error' ? 'No se pudo abrir tu proyecto' : 'Sin proyecto todavía'}</Alert.Title>
              <Alert.Description>{message}</Alert.Description>
            </Alert.Content>
          </Alert>
          <Button onPress={() => location.reload()}>Reintentar</Button>
        </div>
      </main>
    );
  return <Shell onSignOut={signOut} demo={demo} />;
}
