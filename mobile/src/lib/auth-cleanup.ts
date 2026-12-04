// Registro ligero de tareas de limpieza al cerrar sesión (p. ej. desconectar Negocio y vaciar cachés).

type CleanupFn = () => Promise<void> | void;

const cleanups = new Set<CleanupFn>();

export function registerSignOutCleanup(fn: CleanupFn): () => void {
  cleanups.add(fn);
  return () => {
    cleanups.delete(fn);
  };
}

export async function runSignOutCleanups(): Promise<void> {
  await Promise.all(
    Array.from(cleanups).map(async (fn) => {
      try {
        await fn();
      } catch {
        // Ignora errores individuales para completar la purga de sesión.
      }
    }),
  );
}
