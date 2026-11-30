import type { JSX, ReactNode } from "react";
import { createContext, useContext } from "react";

/**
 * Una pantalla de sección (Marketing, Peticiones, Documentos, Cronología) puede
 * vivir sola o como página dentro de Empresa / Agenda, bajo la cabecera del
 * proyecto y sus pestañas. Incrustada, no repite el título grande (ya lo dice la
 * pestaña) y no deja el hueco de la barra de estado arriba.
 */
const ScreenEmbedContext = createContext(false);

export function ScreenEmbed({ children }: { children: ReactNode }): JSX.Element {
  return <ScreenEmbedContext.Provider value>{children}</ScreenEmbedContext.Provider>;
}

export function useScreenEmbedded(): boolean {
  return useContext(ScreenEmbedContext);
}
