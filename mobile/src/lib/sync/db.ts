// Base de datos local SQLite (WAL) compartida por Negocio y Portal en Android/iOS.
// Reemplaza la serialización masiva en AsyncStorage por lecturas/escrituras
// transaccionales locales y colas persistentes (_outbox y _media_outbox).

import * as SQLite from "expo-sqlite";
import { Platform } from "react-native";

import { registerSignOutCleanup } from "../auth-cleanup";

const DB_NAME = "schwarck_v2.db";

let dbInstance: SQLite.SQLiteDatabase | null = null;
let initialized = false;

export function getLocalDb(): SQLite.SQLiteDatabase | null {
  if (Platform.OS === "web") return null;
  if (!dbInstance) {
    dbInstance = SQLite.openDatabaseSync(DB_NAME);
  }
  if (!initialized && dbInstance) {
    dbInstance.execSync(`
      PRAGMA journal_mode = WAL;
      PRAGMA synchronous = NORMAL;
      PRAGMA foreign_keys = ON;

      CREATE TABLE IF NOT EXISTS sync_meta (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
      );

      CREATE TABLE IF NOT EXISTS crm_rows (
        tbl TEXT NOT NULL,
        id TEXT NOT NULL,
        json TEXT NOT NULL,
        server_updated_at TEXT NOT NULL DEFAULT '',
        deleted_at TEXT,
        PRIMARY KEY (tbl, id)
      );
      CREATE INDEX IF NOT EXISTS crm_rows_sync_idx ON crm_rows (tbl, server_updated_at);

      CREATE TABLE IF NOT EXISTS portal_cache (
        client_id TEXT PRIMARY KEY NOT NULL,
        json TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );

      CREATE TABLE IF NOT EXISTS outbox (
        id TEXT PRIMARY KEY NOT NULL,
        scope TEXT NOT NULL,
        tbl TEXT NOT NULL,
        row_id TEXT NOT NULL,
        op TEXT NOT NULL,
        payload TEXT NOT NULL,
        created_at TEXT NOT NULL,
        retries INTEGER NOT NULL DEFAULT 0,
        last_error TEXT
      );
      CREATE INDEX IF NOT EXISTS outbox_scope_idx ON outbox (scope, created_at);

      CREATE TABLE IF NOT EXISTS media_outbox (
        id TEXT PRIMARY KEY NOT NULL,
        bucket TEXT NOT NULL,
        folder TEXT NOT NULL,
        client_id TEXT NOT NULL,
        local_uri TEXT NOT NULL,
        file_name TEXT NOT NULL,
        mime TEXT NOT NULL,
        size INTEGER,
        ref_outbox_id TEXT,
        status TEXT NOT NULL DEFAULT 'pending',
        storage_path TEXT,
        created_at TEXT NOT NULL,
        retries INTEGER NOT NULL DEFAULT 0,
        last_error TEXT
      );
      CREATE INDEX IF NOT EXISTS media_outbox_ref_idx ON media_outbox (ref_outbox_id);

      CREATE TABLE IF NOT EXISTS chat_messages (
        id TEXT PRIMARY KEY NOT NULL,
        client_id TEXT NOT NULL,
        author TEXT NOT NULL,
        body TEXT NOT NULL DEFAULT '',
        reply_to_id TEXT,
        audio_path TEXT,
        duration_ms INTEGER,
        converted_task_id TEXT,
        created_at TEXT NOT NULL
      );

      CREATE VIRTUAL TABLE IF NOT EXISTS chat_messages_fts
        USING fts5(id UNINDEXED, author, body);
    `);
    initialized = true;
  }
  return dbInstance;
}

export function getSyncMeta(key: string): string | null {
  const db = getLocalDb();
  if (!db) return null;
  const row = db.getFirstSync<{ value: string }>("SELECT value FROM sync_meta WHERE key = ?", [key]);
  return row?.value ?? null;
}

export function setSyncMeta(key: string, value: string): void {
  const db = getLocalDb();
  if (!db) return;
  db.runSync(
    "INSERT INTO sync_meta (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    [key, value],
  );
}

export function deleteSyncMeta(key: string): void {
  const db = getLocalDb();
  if (!db) return;
  db.runSync("DELETE FROM sync_meta WHERE key = ?", [key]);
}

/** Limpia por completo las tablas locales al cerrar sesión (garantía B1). */
export function clearLocalDb(): void {
  const db = getLocalDb();
  if (!db) return;
  try {
    db.execSync(`
      DELETE FROM sync_meta;
      DELETE FROM crm_rows;
      DELETE FROM portal_cache;
      DELETE FROM outbox;
      DELETE FROM media_outbox;
    `);
  } catch {
    // sin impacto si aún no se había creado
  }
}

registerSignOutCleanup(() => {
  clearLocalDb();
});
