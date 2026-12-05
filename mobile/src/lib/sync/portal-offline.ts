// Caché SQLite WAL y cola Offline-First para el Portal de Clientes (F8).
// Permite consultar portales sin señal y encolar mensajes de chat, fotos,
// entregas, veredictos y recursos cuando no hay conectividad.

import type { PickedPortalFile } from "../portal-media";
import { uploadPortalFile } from "../portal-media";
import type { PortalDataset } from "../types";
import { getLocalDb } from "./db";

export type PortalOutboxOpKind =
  | "comment"
  | "submission"
  | "verdict"
  | "resource"
  | "work_cycle";

export interface PortalOutboxItem {
  id: string;
  clientId: string;
  kind: PortalOutboxOpKind;
  payload: Record<string, unknown>;
  createdAt: string;
  retries: number;
  lastError?: string | null;
}

export interface PortalMediaOutboxItem {
  id: string;
  bucket: string;
  folder: "entregas" | "recursos" | "chat";
  clientId: string;
  localUri: string;
  fileName: string;
  mime: string;
  size?: number;
  refOutboxId: string;
}

/** Guarda el dataset de un portal en SQLite WAL (arranque instantáneo y lectura offline). */
export function writePortalCacheToSqlite(clientId: string, dataset: PortalDataset): void {
  const db = getLocalDb();
  if (!db || !clientId) return;
  try {
    db.runSync(
      "INSERT INTO portal_cache (client_id, json, updated_at) VALUES (?, ?, ?) ON CONFLICT(client_id) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
      [clientId, JSON.stringify(dataset), new Date().toISOString()],
    );
  } catch {
    // sin impacto
  }
}

/** Lee el dataset en caché de un portal desde SQLite WAL. */
export function readPortalCacheFromSqlite(clientId: string): PortalDataset | null {
  const db = getLocalDb();
  if (!db || !clientId) return null;
  try {
    const row = db.getFirstSync<{ json: string }>(
      "SELECT json FROM portal_cache WHERE client_id = ?",
      [clientId],
    );
    if (!row?.json) return null;
    return JSON.parse(row.json) as PortalDataset;
  } catch {
    return null;
  }
}

/** Encola una operación de Portal para enviarla en cuanto vuelva la conexión (F8). */
export function enqueuePortalOutbox(params: {
  clientId: string;
  kind: PortalOutboxOpKind;
  payload: Record<string, unknown>;
  media?: {
    folder: "entregas" | "recursos" | "chat";
    file: PickedPortalFile;
  };
}): string {
  const db = getLocalDb();
  const id = `pt-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
  if (!db) return id;
  const now = new Date().toISOString();

  db.withTransactionSync(() => {
    db.runSync(
      "INSERT INTO outbox (id, scope, tbl, row_id, op, payload, created_at, retries) VALUES (?, 'portal', ?, ?, 'enqueue', ?, ?, 0)",
      [id, params.kind, params.clientId, JSON.stringify(params.payload), now],
    );
    if (params.media) {
      const mId = `med-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
      db.runSync(
        "INSERT INTO media_outbox (id, bucket, folder, client_id, local_uri, file_name, mime, size, ref_outbox_id, status, created_at, retries) VALUES (?, 'portal', ?, ?, ?, ?, ?, ?, ?, 'pending', ?, 0)",
        [
          mId,
          params.media.folder,
          params.clientId,
          params.media.file.uri,
          params.media.file.name,
          params.media.file.mime,
          params.media.file.size ?? null,
          id,
          now,
        ],
      );
    }
  });
  return id;
}

export function listPortalOutbox(limit = 50): PortalOutboxItem[] {
  const db = getLocalDb();
  if (!db) return [];
  const rows = db.getAllSync<{
    id: string;
    tbl: string;
    row_id: string;
    payload: string;
    created_at: string;
    retries: number;
    last_error: string | null;
  }>(
    "SELECT id, tbl, row_id, payload, created_at, retries, last_error FROM outbox WHERE scope = 'portal' ORDER BY created_at ASC LIMIT ?",
    [limit],
  );
  return rows.map((r) => ({
    id: r.id,
    clientId: r.row_id,
    kind: r.tbl as PortalOutboxOpKind,
    payload: JSON.parse(r.payload || "{}") as Record<string, unknown>,
    createdAt: r.created_at,
    retries: r.retries,
    lastError: r.last_error,
  }));
}

export function countPortalOutbox(): number {
  const db = getLocalDb();
  if (!db) return 0;
  const r = db.getFirstSync<{ n: number }>("SELECT COUNT(*) as n FROM outbox WHERE scope = 'portal'");
  return r?.n ?? 0;
}

/**
 * Drena la cola offline del Portal: primero sube los binarios pendientes en media_outbox
 * a Supabase Storage y luego despacha cada operación en orden FIFO.
 */
export async function flushPortalOutbox(params: {
  userId: string;
  dispatch: (item: PortalOutboxItem, uploadedPath?: string | null) => Promise<void>;
}): Promise<{ flushed: number; remaining: number }> {
  const db = getLocalDb();
  if (!db) return { flushed: 0, remaining: 0 };
  const items = listPortalOutbox(30);
  let flushed = 0;

  for (const item of items) {
    try {
      const mediaRow = db.getFirstSync<{
        id: string;
        folder: string;
        client_id: string;
        local_uri: string;
        file_name: string;
        mime: string;
        size: number | null;
        storage_path: string | null;
      }>("SELECT id, folder, client_id, local_uri, file_name, mime, size, storage_path FROM media_outbox WHERE ref_outbox_id = ? LIMIT 1", [
        item.id,
      ]);

      let uploadedPath: string | null = mediaRow?.storage_path || null;
      if (mediaRow && !uploadedPath) {
        const folder = mediaRow.folder === "recursos" ? "recursos" : "entregas";
        uploadedPath = await uploadPortalFile({
          clientId: mediaRow.client_id,
          userId: params.userId,
          folder,
          file: {
            uri: mediaRow.local_uri,
            name: mediaRow.file_name,
            mime: mediaRow.mime,
            size: mediaRow.size ?? undefined,
            kind: mediaRow.mime.startsWith("video/")
              ? "video"
              : mediaRow.mime.startsWith("image/")
                ? "image"
                : mediaRow.mime === "application/pdf"
                  ? "doc"
                  : "file",
          },
        });
        db.runSync("UPDATE media_outbox SET status = 'uploaded', storage_path = ? WHERE id = ?", [
          uploadedPath,
          mediaRow.id,
        ]);
      }

      await params.dispatch(item, uploadedPath);
      db.withTransactionSync(() => {
        db.runSync("DELETE FROM media_outbox WHERE ref_outbox_id = ?", [item.id]);
        db.runSync("DELETE FROM outbox WHERE id = ?", [item.id]);
      });
      flushed += 1;
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Error de sincronización";
      db.runSync("UPDATE outbox SET retries = retries + 1, last_error = ? WHERE id = ?", [
        msg,
        item.id,
      ]);
      // Ante fallo de red, detener el lote y reintentar cuando vuelva señal
      if (/network|fetch|sin conexión|timeout|failed/i.test(msg)) break;
    }
  }

  return { flushed, remaining: countPortalOutbox() };
}
