// Opciones de la app que se guardan en este teléfono y cambian lo que se ve en varias
// pantallas a la vez. Cada una arranca con el valor de DEFAULTS.

import AsyncStorage from "@react-native-async-storage/async-storage";
import { useSyncExternalStore } from "react";

const KEY = "schwarck:mobile:opciones:v1";

export interface Opciones {
  /** «Pegar de Nexus» en el menú de crear y en el reporte del día. */
  nexus: boolean;
}
const DEFAULTS: Opciones = { nexus: false };

let current = DEFAULTS;
const listeners = new Set<() => void>();
const emit = () => listeners.forEach((fn) => fn());

void AsyncStorage.getItem(KEY)
  .then((raw) => {
    if (!raw) return;
    current = { ...DEFAULTS, ...(JSON.parse(raw) as Partial<Opciones>) };
    emit();
  })
  .catch(() => {});

function subscribe(fn: () => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

export const useOpciones = (): Opciones => useSyncExternalStore(subscribe, () => current);

export function setOpcion<K extends keyof Opciones>(key: K, value: Opciones[K]): void {
  current = { ...current, [key]: value };
  emit();
  void AsyncStorage.setItem(KEY, JSON.stringify(current)).catch(() => {});
}
