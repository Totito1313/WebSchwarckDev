import { ToastProvider, useToast as useHeroToast } from "heroui-native";
import type { JSX, ReactNode } from "react";
import { useEffect, useMemo, useRef } from "react";

/**
 * Toasts que se ven aunque haya una hoja abierta.
 *
 * Las hojas son Modals nativos: el toast de la raíz quedaba detrás de ellas y
 * los avisos de un formulario («El enlace debe empezar por https://») no se
 * veían. Cada hoja monta su propio ToastProvider de HeroUI (su capa se pinta
 * dentro de la ventana de la hoja) y `useToast` decide dónde sale cada toast:
 * encima de la hoja abierta más reciente o, si la acción acaba de cerrarla
 * (guardar y cerrar), en la pantalla, para que no se vaya con ella.
 */
type HeroToast = ReturnType<typeof useHeroToast>["toast"];
type ShowOptions = Parameters<HeroToast["show"]>[0];

type SheetTarget = { toast: HeroToast; isOpen: () => boolean };

const sheets: SheetTarget[] = [];
const rootRef: { current: HeroToast | null } = { current: null };

/** Lo que tarda en decidirse: lo justo para que un cierre recién pedido ya conste. */
const ROUTE_DELAY = 60;

/** En la raíz de la app: el toaster de la pantalla. */
export function RootToastBridge(): null {
  const { toast } = useHeroToast();
  useEffect(() => {
    rootRef.current = toast;
    return () => {
      if (rootRef.current === toast) rootRef.current = null;
    };
  }, [toast]);
  return null;
}

function SheetToastBridge({ open }: { open: boolean }): null {
  const { toast } = useHeroToast();
  const openRef = useRef(open);
  useEffect(() => {
    openRef.current = open;
  });
  useEffect(() => {
    const target: SheetTarget = { toast, isOpen: () => openRef.current };
    sheets.push(target);
    return () => {
      const i = sheets.indexOf(target);
      if (i >= 0) sheets.splice(i, 1);
    };
  }, [toast]);
  return null;
}

/** Dentro de cada hoja: sus toasts se pintan en la ventana de la hoja, encima de ella. */
export function SheetToastHost({
  open,
  children,
}: {
  open: boolean;
  children: ReactNode;
}): JSX.Element {
  return (
    <ToastProvider>
      {children}
      <SheetToastBridge open={open} />
    </ToastProvider>
  );
}

/** Igual que el `useToast` de HeroUI, pero el toast sale donde se ve. */
export function useToast(): ReturnType<typeof useHeroToast> {
  const base = useHeroToast();
  const toast = useMemo<HeroToast>(
    () => ({
      ...base.toast,
      show: (options: ShowOptions) => {
        setTimeout(() => {
          let sheet: SheetTarget | undefined;
          for (let i = sheets.length - 1; i >= 0 && !sheet; i--) {
            if (sheets[i].isOpen()) sheet = sheets[i];
          }
          (sheet?.toast ?? rootRef.current ?? base.toast).show(options);
        }, ROUTE_DELAY);
        return "";
      },
    }),
    [base.toast]
  );
  return { ...base, toast };
}
