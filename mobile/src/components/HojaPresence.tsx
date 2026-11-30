import type { JSX, ReactNode } from "react";
import { createContext, useContext, useState } from "react";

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
  // Guarda la hoja que se abre para poder seguir pintándola mientras sale.
  if (presenceKey !== null && kept?.key !== presenceKey) {
    setKept({ key: presenceKey, node: children });
  }

  const present = presenceKey !== null;
  const node = present ? children : kept ? kept.node : null;
  if (!node) return null;

  const value: PresenceValue = {
    present,
    onExited: () => {
      if (!present) setKept(null);
    },
  };
  return <HojaPresenceContext.Provider value={value}>{node}</HojaPresenceContext.Provider>;
}
