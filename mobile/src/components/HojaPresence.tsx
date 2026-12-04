import type { JSX, ReactNode } from "react";
import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

/**
 * Presencia de las hojas (cajones) para que también se animen al cerrarse
 * cuando el cierre lo decide el código (guardar, borrar, cambiar de pantalla)
 * y no la persona con el gesto, atrás, la ✕ o el fondo.
 *
 * El anfitrión que decide qué hoja se ve (overlays del portal, hojas de
 * Negocio, menús locales) se envuelve en <HojaPresence>. Cuando su clave pasa
 * a null, HojaPresence sigue pintando la última hoja con `present: false`;
 * la Hoja de dentro baja con su curva de salida y, al terminar, avisa con
 * `onExited` para que se desmonte de verdad.
 */
type PresenceValue = { present: boolean; onExited: () => void };

const ALWAYS_PRESENT: PresenceValue = { present: true, onExited: () => undefined };

const HojaPresenceContext = createContext<PresenceValue>(ALWAYS_PRESENT);

export function useHojaPresence(): PresenceValue {
  return useContext(HojaPresenceContext);
}

/**
 * Las hojas son Modals nativos: un Popover que se abre dentro de una hoja
 * tiene que pintarse en un PortalHost propio de esa hoja (si no, quedaría
 * detrás del Modal). Cada Hoja publica aquí el nombre de su host.
 */
const HojaPortalContext = createContext<string | undefined>(undefined);

export function HojaPortalProvider({
  name,
  children,
}: {
  name: string;
  children: ReactNode;
}): JSX.Element {
  return <HojaPortalContext.Provider value={name}>{children}</HojaPortalContext.Provider>;
}

/** Host de portal de la hoja más cercana (undefined fuera de una hoja). */
export function useHojaPortalHost(): string | undefined {
  return useContext(HojaPortalContext);
}

/**
 * Atrás (Android) dentro de una hoja: la hoja es un Modal y el botón le llega
 * a ella, que se cerraría entera con lo escrito. Lo que se abre encima dentro
 * de la hoja (popovers, calendarios) se registra aquí mientras está abierto, y
 * atrás cierra primero lo último que se abrió.
 */
export type HojaBackRegistry = { push: (onBack: () => void) => () => void };

const HojaBackContext = createContext<HojaBackRegistry | null>(null);

export function HojaBackProvider({
  registry,
  children,
}: {
  registry: HojaBackRegistry;
  children: ReactNode;
}): JSX.Element {
  return <HojaBackContext.Provider value={registry}>{children}</HojaBackContext.Provider>;
}

/** Mientras `active`, atrás llama a `onBack` en vez de cerrar la hoja. */
export function useHojaBackGuard(active: boolean, onBack: () => void): void {
  const registry = useContext(HojaBackContext);
  const latest = useRef(onBack);
  useEffect(() => {
    latest.current = onBack;
  });
  useEffect(() => {
    if (!active || !registry) return;
    return registry.push(() => latest.current());
  }, [active, registry]);
}

/** Reinicia la presencia para lo que se pinta dentro de una hoja (hojas anidadas). */
export function HojaPresenceReset({ children }: { children: ReactNode }): JSX.Element {
  return (
    <HojaPresenceContext.Provider value={ALWAYS_PRESENT}>{children}</HojaPresenceContext.Provider>
  );
}

export function HojaPresence({
  presenceKey,
  children,
}: {
  /** Identifica la hoja visible; null cuando no hay ninguna. */
  presenceKey: string | null;
  children: ReactNode;
}): JSX.Element | null {
  const [kept, setKept] = useState<{ key: string; node: ReactNode } | null>(null);
  if (presenceKey !== null && kept?.key !== presenceKey) {
    setKept({ key: presenceKey, node: children });
  }

  const present = presenceKey !== null;
  const presentRef = useRef(present);
  useLayoutEffect(() => {
    presentRef.current = present;
  }, [present]);

  const onExited = useCallback(() => {
    if (!presentRef.current) setKept(null);
  }, []);

  const value = useMemo<PresenceValue>(() => ({ present, onExited }), [present, onExited]);

  const node = present ? children : kept ? kept.node : null;
  if (!node) return null;

  return <HojaPresenceContext.Provider value={value}>{node}</HojaPresenceContext.Provider>;
}
