// Panel › Apps › Gráficos: la galería del estudio de gráficos, con los diseños de la
// app. Al abrir uno se pasa al editor a pantalla completa (/apps/tienda/).
import { useEffect, useState } from 'react';
import { Spinner } from '@heroui/react';
import { Galeria } from '../graficos/Galeria.jsx';
import { loadFonts } from '../graficos/motor.js';
import { usePanel } from './datos.jsx';
import '../graficos/graficos.css';

export default function AppGraficos({ app }) {
  const { apps } = usePanel();
  // Las plantillas miden los textos: sin sus letras cargadas saldrían descolocadas.
  const [ready, setReady] = useState(false);
  useEffect(() => void loadFonts(['inter', 'anton', 'fraunces', 'caveat']).then(() => setReady(true)), []);
  if (!ready) return <div className="grid h-64 place-items-center"><Spinner /></div>;
  return <Galeria key={app.id} app={app} apps={apps} authed onOpen={(d) => location.assign(`/apps/tienda/?app=${d.app}&d=${d.id}`)} />;
}
