// Panel › Apps: se elige la app y, dentro de ella, lo que se quiere ver. Cada app
// enseña solo las partes que tiene: CeroFiao, reseñas; Schwarck Studio, su APK…
import { Suspense, lazy, useMemo, useState } from 'react';
import { ArrowUpRightFromSquare, LogoAndroid, LogoGooglePlay, Megaphone, Palette, Plus, SquareListUl, Star, Globe } from '@gravity-ui/icons';
import { Button, Card, Chip, Spinner } from '@heroui/react';
import { playLine, playOf } from '../../apps-data.js';
import { PageHeader } from '../kit/parts.jsx';
import { Segment } from '../kit/Segment.jsx';
import { AppApk } from './AppApk.jsx';
import { AppDatos, NuevaApp } from './AppDatos.jsx';
import { NovedadesCeroFiao, NovedadesStudio } from './AppNovedades.jsx';
import { AppPagina } from './AppPagina.jsx';
import { AppPlay } from './AppPlay.jsx';
import { AppResenas } from './AppResenas.jsx';
import { usePanel } from './datos.jsx';
import { AppIcon } from './piezas.jsx';
import { Scene, useRoute } from './rutas.jsx';

const AppGraficos = lazy(() => import('./AppGraficos.jsx'));

const PART = {
  play: ['Google Play', LogoGooglePlay],
  apk: ['Versiones y APK', LogoAndroid],
  novedades: ['Novedades', Megaphone],
  resenas: ['Reseñas', Star],
  graficos: ['Gráficos', Palette],
  pagina: ['Página pública', Globe],
  datos: ['Datos', SquareListUl],
};
const OWN = { cerofiao: ['play', 'novedades', 'resenas', 'graficos', 'pagina', 'datos'], studio: ['play', 'apk', 'novedades', 'graficos', 'pagina', 'datos'] };
const partsOf = (app) => OWN[app.id] || ['play', 'graficos', 'pagina', 'datos'];

function Parte({ app, part }) {
  if (part === 'apk') return <AppApk />;
  if (part === 'novedades') return app.id === 'studio' ? <NovedadesStudio /> : <NovedadesCeroFiao />;
  if (part === 'resenas') return <AppResenas />;
  if (part === 'graficos') {
    return (
      <Suspense fallback={<div className="grid h-64 place-items-center"><Spinner /></div>}>
        <AppGraficos app={app} />
      </Suspense>
    );
  }
  if (part === 'pagina') return <AppPagina app={app} />;
  if (part === 'datos') return <AppDatos app={app} />;
  return <AppPlay app={app} />;
}

export function Apps({ route }) {
  const { apps, play, apk, reviews } = usePanel();
  const { go } = useRoute();
  const [creating, setCreating] = useState(false);
  const app = apps.find((a) => a.id === route.app) || apps[0];
  const parts = partsOf(app);
  const part = parts.includes(route.part) ? route.part : 'play';
  const pending = reviews.filter((r) => r.status === 'pending').length;
  const [text, color] = playLine(playOf(app.id, play[app.id]));
  const at = apps.indexOf(app) * 10 + parts.indexOf(part);

  // Al cambiar de app se queda en la misma parte, si la otra la tiene.
  const selector = useMemo(() => apps.map((a) => ({ id: a.id, label: a.name, href: `/apps/#${a.id}/${partsOf(a).includes(part) ? part : 'play'}`, icon: () => <AppIcon app={a} size="sm" /> })), [apps, part]);
  const tabs = useMemo(() => parts.map((p) => ({ id: p, label: p === 'resenas' && pending ? `${PART[p][0]} · ${pending}` : PART[p][0], href: `/apps/#${app.id}/${p}`, icon: PART[p][1] })), [parts, app.id, pending]);

  return (
    <div className="flex flex-col gap-5">
      <PageHeader
        title="Apps"
        description="La ficha de Google Play, las versiones, los gráficos y la página de cada una."
        actions={(
          <Button variant="secondary" onPress={() => setCreating(true)}>
            <Plus />
            Nueva app
          </Button>
        )}
      />
      <Segment items={selector} value={app.id} label="App" className="pn-apps" />

      <Scene id={app.id} index={apps.indexOf(app)} value={app} shift={20}>
        {(a) => (
          <Card className="pn-hero">
            <AppIcon app={a} size="xl" />
            <div className="min-w-0 flex-1">
              <h2 className="text-xl font-semibold tracking-tight sm:text-2xl">{a.full || a.name}</h2>
              <p className="text-sm text-muted">{a.kind}</p>
              <div className="mt-2.5 flex flex-wrap gap-1.5">
                <Chip size="sm" variant="soft" color={color}>Google Play: {text.toLowerCase()}</Chip>
                {a.id === 'studio' && apk?.versionName && <Chip size="sm" variant="soft">APK {apk.versionName}</Chip>}
                {a.category && <Chip size="sm" variant="soft">{a.category}</Chip>}
              </div>
            </div>
            {a.page && (
              <Button variant="secondary" onPress={() => open(a.page, '_blank', 'noopener')}>
                <ArrowUpRightFromSquare />
                Ver la página
              </Button>
            )}
          </Card>
        )}
      </Scene>

      <Segment items={tabs} value={part} label={`Partes de ${app.name}`} />

      <Scene id={`${app.id}/${part}`} index={at} value={{ app, part }} shift={24}>
        {(v) => <Parte key={v.app.id} app={apps.find((a) => a.id === v.app.id) || v.app} part={v.part} />}
      </Scene>

      {creating && <NuevaApp onClose={() => setCreating(false)} onDone={(id) => go(`/apps/#${id}/datos`)} />}
    </div>
  );
}
