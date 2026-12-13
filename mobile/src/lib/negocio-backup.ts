// Copias de seguridad de Negocio en Supabase (bucket `negocio-backups`), con el mismo formato que la
// web y el escritorio (`desktop/crates/schwarck-core/src/backup.rs`): una copia hecha aquí se
// restaura allí y al revés. Cada copia lleva sus cifras en `crm_files.meta.backup` para listarla
// sin abrirla.
//
// La automática del día se hace al abrir el Negocio: si no se apagaron, si este teléfono aún no
// hizo la de hoy y si algo cambió desde su última copia. Se guardan las últimas `keep` automáticas
// de este teléfono (14 si no se dice) y, de las demás suyas, las 20 últimas.

import { backupAutoOn, backupData, backupHash, backupKeep, localDayOf, makeBackup } from "./negocio-ajustes";
import type { BackupMeta } from "./negocio-ajustes";
import { BUCKET_BACKUPS, forgetNgFile, genCrmId, listNgFiles, uploadNgFile } from "./negocio-storage";
import type { NgFileRow } from "./negocio-storage";
import type { NgData } from "./negocio-types";
import { getSyncMeta, setSyncMeta } from "./sync/db";

const DB_ID_KEY = "db:id";
const OTHERS_KEEP = 20;

export interface RemoteBackup {
  row: NgFileRow;
  meta: BackupMeta;
}

/** El nombre propio de este teléfono para sus copias (como `db_id` del escritorio). */
export function deviceDbId(): string {
  const have = getSyncMeta(DB_ID_KEY);
  if (have) return have;
  const id = genCrmId("db");
  setSyncMeta(DB_ID_KEY, id);
  return id;
}

/** Las copias que hay en Supabase (de este teléfono o de otro equipo), la más nueva primero. */
export async function listRemoteBackups(): Promise<RemoteBackup[]> {
  const rows = await listNgFiles();
  return rows
    .filter((r) => r.kind === "backup" && r.meta && typeof r.meta.backup === "object" && r.meta.backup)
    .map((r) => ({ row: r, meta: (r.meta as { backup: BackupMeta }).backup }))
    .sort((a, b) => (b.meta.at || "").localeCompare(a.meta.at || ""));
}

/** Hace una copia y la sube. */
export async function uploadBackup(data: NgData, kind: "manual" | "restore" | "auto"): Promise<BackupMeta> {
  const { text, meta } = makeBackup(data, kind, deviceDbId());
  await uploadNgFile({
    kind: "backup",
    bucket: BUCKET_BACKUPS,
    name: `negocio-${meta.id.slice(0, 10)}.json`,
    mime: "application/json",
    text,
    meta: { backup: meta },
    path: `backups/${meta.at.slice(0, 4)}/${meta.at.slice(5, 7)}/${meta.id.toLowerCase()}.json`,
  });
  return meta;
}

/** La huella de lo que hay ahora (para saber si una copia está al día). */
export const currentBackupHash = (data: NgData): string => backupHash(JSON.stringify(backupData(data)));

/** La copia automática del día. Devuelve la copia hecha, o nada si no tocaba. */
export async function scheduledBackup(data: NgData): Promise<BackupMeta | null> {
  if (!backupAutoOn(data.settings)) return null;
  const own = deviceDbId();
  const list = await listRemoteBackups();
  const today = localDayOf(new Date().toISOString());
  const mine = list.filter((b) => b.meta.db === own);
  if (mine.some((b) => b.meta.kind === "auto" && localDayOf(b.meta.at) === today)) return null;
  if (mine[0] && mine[0].meta.hash === currentBackupHash(data)) return null;
  const meta = await uploadBackup(data, "auto");
  // Las automáticas más viejas que las últimas `keep` se van; las demás, a partir de 20.
  const keep = backupKeep(data.settings);
  const autos = mine.filter((b) => b.meta.kind === "auto").slice(Math.max(0, keep - 1));
  const others = mine.filter((b) => b.meta.kind !== "auto").slice(OTHERS_KEEP);
  for (const old of [...autos, ...others]) {
    await forgetNgFile(old.row).catch(() => undefined);
  }
  return meta;
}
