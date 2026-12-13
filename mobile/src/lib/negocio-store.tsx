// Negocio en el teléfono: los datos del panel del estudio (/admin) con la misma
// API del Worker que usa la web (/api/admin/crm). Se cargan enteros al abrir,
// cada cambio se aplica aquí al momento y se manda en lotes en segundo plano.
// Si no hay conexión, los cambios esperan en una fila guardada en el teléfono.
//
// En el modo demostración del estudio se trabaja sobre datos de ejemplo que
// solo viven en memoria.

import AsyncStorage from "@react-native-async-storage/async-storage";
import * as SecureStore from "expo-secure-store";
import type { JSX, ReactNode } from "react";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { AppState, Platform } from "react-native";

import { registerSignOutCleanup } from "./auth-cleanup";
import { todayIso } from "./format";
import { clearBridgeCache, syncBridgeNow } from "./negocio-bridge";
import type { BridgeSyncResult } from "./negocio-bridge";
import { elapsedMs, nowIso, ngUid, runningEntry } from "./negocio-calc";
import { buildNegocioDemo } from "./negocio-demo";
import { clearPanelImageCache, recoverPendingPhoto } from "./negocio-media";
import type { PickedPhoto } from "./negocio-media";
import { clearSignedStorage, forgetNgFile, uploadNgFile } from "./negocio-storage";
import { stampSpace, withDocBilling } from "./negocio-ajustes";
import { scheduledBackup } from "./negocio-backup";
import { getSyncMeta, setSyncMeta } from "./sync/db";
import type { NgFileKind } from "./negocio-storage";
import type {
  NgCol,
  NgCustomer,
  NgData,
  NgDoc,
  NgDocPub,
  NgItem,
  NgOp,
  NgSettings,
  NgSource,
  NgTimeEntry,
} from "./negocio-types";
import { hapticSuccess, hapticTap, usePortal } from "./portal-store";
import { supabase } from "./supabase";
import {
  applyLocalCrmMutation,
  countCrmOutbox,
  listRejectedCrm,
  pullCrmDeltaFromSupabase,
  pushCrmOutboxToSupabase,
  readCrmSnapshotFromSqlite,
  writeCrmSnapshotToSqlite,
} from "./sync/crm-sync";

import { NEGOCIO_ORIGIN } from "./negocio-config";

export { NEGOCIO_ORIGIN };
const API_BASE = `${NEGOCIO_ORIGIN}/api/admin`;

const CACHE_KEY = "schwarck:mobile:negocio:cache:v1";
const QUEUE_KEY = "schwarck:mobile:negocio:queue:v1";
const LINKED_KEY = "schwarck:mobile:negocio:linked";
const PREVIEW_KEY = "schwarck:mobile:negocio:preview-demo";
const SECRET_KEY = "schwarck_negocio_panel_pass";

const BATCH = 40;
const FLUSH_DELAY = 700;

/** Dónde se recuerda el espacio a la vista (el mismo nombre que en el escritorio). */
const SPACE_FILTER_KEY = "ui:space_filter:v1";

const COLLECTIONS: NgCol[] = [
  "customers",
  "catalog",
  "paytemplates",
  "docs",
  "projects",
  "tasks",
  "time",
  "expenses",
  "vendors",
  "categories",
  "pages",
  "leads",
  "brands",
  "campaigns",
  "posts",
  "spaces",
];

class NgHttpError extends Error {
  status: number;
  constructor(message: string, status: number) {
    super(message);
    this.status = status;
  }
}

async function api<T>(path: string, init: { method?: string; body?: unknown } = {}): Promise<T> {
  const method = init.method || "GET";
  const res = await fetch(`${API_BASE}${path}`, {
    method,
    credentials: "include",
    headers: {
      Accept: "application/json",
      // El Worker solo acepta escrituras que digan venir del propio sitio.
      Origin: NEGOCIO_ORIGIN,
      ...(init.body !== undefined ? { "Content-Type": "application/json" } : null),
    },
    body: init.body !== undefined ? JSON.stringify(init.body) : undefined,
  });
  const json = (await res.json().catch(() => ({}))) as T & { error?: string };
  if (!res.ok) throw new NgHttpError(json?.error || "No se pudo completar.", res.status);
  return json;
}

function normalize(
  raw: Partial<NgData>,
  prevPub?: Record<string, NgDocPub>
): NgData {
  const out = { settings: (raw.settings as NgData["settings"]) || {} } as NgData;
  for (const col of COLLECTIONS) {
    const list = raw[col];
    (out as unknown as Record<string, unknown>)[col] = Array.isArray(list) ? list : [];
  }
  if (raw.pub && typeof raw.pub === "object" && !Array.isArray(raw.pub)) {
    out.pub = raw.pub as Record<string, NgDocPub>;
  } else {
    out.pub = prevPub || {};
  }
  return out;
}

const DOC_PREFIX: Record<string, string> = { invoice: "FAC", quote: "COT", receipt: "REC", proposal: "PRO" };

/** Numeración de la demo, la misma regla que el Worker: por tipo y año, sin reutilizar. */
function numberDemoDoc(doc: NgDoc, list: NgDoc[]): NgDoc {
  const before = list.find((d) => d.id === doc.id);
  if (before?.number && before.type === doc.type) return doc.number === before.number ? doc : { ...doc, number: before.number };
  if (doc.number || !DOC_PREFIX[String(doc.type)]) return doc;
  const year = /^\d{4}-\d{2}-\d{2}$/.test(doc.issueDate || "") ? String(doc.issueDate).slice(0, 4) : todayIso().slice(0, 4);
  const prefix = `${DOC_PREFIX[String(doc.type)]}-${year}-`;
  let top = 0;
  for (const other of list) {
    if (typeof other.number === "string" && other.number.startsWith(prefix)) top = Math.max(top, Number(other.number.slice(prefix.length)) || 0);
  }
  return { ...doc, number: prefix + String(top + 1).padStart(4, "0") };
}

function upsert<T extends { id: string }>(list: T[], item: T): T[] {
  const at = list.findIndex((x) => x.id === item.id);
  if (at < 0) return [...list, item];
  const next = list.slice();
  next[at] = item;
  return next;
}

interface NegocioSyncContextValue {
  syncing: boolean;
  pending: number;
  offline: boolean;
  lastSyncAt: string | null;
  notice: string | null;
  clearNotice: () => void;
}

interface NegocioContextValue {
  /** Solo el estudio ve Negocio. */
  available: boolean;
  source: NgSource;
  data: NgData | null;
  loading: boolean;
  needsLogin: boolean;
  error: string | null;
  rememberedLogin: boolean;
  connect: (password: string, remember: boolean) => Promise<void>;
  disconnect: () => Promise<void>;
  previewDemo: (on: boolean) => Promise<void>;
  refresh: () => Promise<void>;
  put: (col: NgCol, item: NgItem) => void;
  remove: (col: NgCol, id: string) => void;
  /** Datos del negocio (biblioteca de bloques y secciones, firma, logo…). */
  putSettings: (next: NgSettings) => void;
  /** El espacio a la vista (`""`: todos). Es de este teléfono, como en el escritorio. */
  spaceFilter: string;
  setSpaceFilter: (id: string) => void;
  /**
   * Manda ya lo pendiente y espera la respuesta (el servidor numera los documentos).
   * Devuelve false si no se pudo (sin conexión o sesión caducada). En la demo, true.
   */
  syncNow: () => Promise<boolean>;
  /** Lo último que hay de un documento (también lo que acaba de devolver el servidor). */
  peekDoc: (id: string) => NgDoc | null;
  /** Crea (o reutiliza) el enlace público /documento/#token. Lo guarda antes si hace falta. */
  shareDoc: (id: string) => Promise<NgDoc>;
  deleteFile: (file: string | { id: string; bucket?: string; path?: string } | null | undefined) => void;
  /** Sube una foto (JPEG ya reducido) a crm:file:<id>. En la demo se queda en el teléfono. */
  uploadFile: (file: { uri: string; type: string; name?: string; size?: number }, opts?: NgUploadOpts) => Promise<NgUploaded>;
  /** Foto que quedó sin usar porque Android cerró la app con la cámara abierta. */
  pendingPhoto: PickedPhoto | null;
  takePendingPhoto: () => PickedPhoto | null;
  /** Recarga únicamente el estado público de los enlaces (/api/admin/crm/pub: vistas, firmas y rechazos). */
  refreshPub: () => Promise<boolean>;
  /** Sincroniza proyectos, hitos, documentos (y opcionalmente clientes) con los portales en Supabase. */
  syncPortalsNow: (opts?: { customers?: boolean }) => Promise<BridgeSyncResult | null>;
  startTimer: (opts?: { projectId?: string; taskId?: string; note?: string }) => NgTimeEntry | null;
  pauseTimer: () => void;
  resumeTimer: () => void;
  stopTimer: () => NgTimeEntry | null;
  discardTimer: () => void;
}

/** Para qué es un archivo y qué fila lo usa (así sale bien en Archivos, como en el escritorio). */
export interface NgUploadOpts {
  kind?: NgFileKind;
  ownerTable?: string;
  ownerId?: string;
}

export interface NgUploaded {
  id: string;
  type: string;
  name: string;
  size: number;
  /** En Supabase Storage (lo que sube este teléfono desde ahora, como el escritorio). */
  bucket?: string;
  path?: string;
  /** Solo en la demo: la foto vive en el teléfono. */
  localUri?: string;
}

const FILE_BYTES = 3_000_000;

const NegocioContext = createContext<NegocioContextValue | null>(null);
const NegocioSyncContext = createContext<NegocioSyncContextValue>({
  syncing: false,
  pending: 0,
  offline: false,
  lastSyncAt: null,
  notice: null,
  clearNotice: () => {},
});

export function useNegocioSync(): NegocioSyncContextValue {
  return useContext(NegocioSyncContext);
}

export function NegocioProvider({ children }: { children: ReactNode }): JSX.Element {
  const { mode, studio, authenticated } = usePortal();

  const [linked, setLinked] = useState(false);
  const [preview, setPreview] = useState(false);
  const [prefsReady, setPrefsReady] = useState(false);
  const [rememberedLogin, setRememberedLogin] = useState(false);

  const [data, setData] = useState<NgData | null>(null);
  const [loading, setLoading] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [pending, setPending] = useState(0);
  const [offline, setOffline] = useState(false);
  const [needsLogin, setNeedsLogin] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [lastSyncAt, setLastSyncAt] = useState<string | null>(null);
  const [pendingPhoto, setPendingPhoto] = useState<PickedPhoto | null>(null);

  const dataRef = useRef<NgData | null>(null);
  const queueRef = useRef(new Map<string, NgOp>());
  const busyRef = useRef(false);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const retryRef = useRef(0);
  const batchRef = useRef(BATCH);
  const sourceRef = useRef<NgSource>("none");
  const needsLoginRef = useRef(false);
  const bridgeTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const lastBridgeAtRef = useRef(0);
  const lastPubCheckRef = useRef(0);
  const supabaseCrmRef = useRef(false);

  const available = authenticated && studio;

  useEffect(() => {
    if (!available) return;
    let alive = true;
    void recoverPendingPhoto().then((photo) => {
      if (alive && photo) setPendingPhoto(photo);
    });
    return () => {
      alive = false;
    };
  }, [available]);
  const source: NgSource = !available
    ? "none"
    : mode === "demo-studio"
      ? "demo"
      : mode === "live"
        ? linked
          ? "live"
          : preview
            ? "demo"
            : "none"
        : "none";

  // Las funciones que corren fuera del render (temporizadores, respuestas) leen estos espejos.
  useLayoutEffect(() => {
    sourceRef.current = source;
  }, [source]);
  useLayoutEffect(() => {
    needsLoginRef.current = needsLogin;
  }, [needsLogin]);
  useLayoutEffect(() => {
    dataRef.current = data;
  }, [data]);

  const commit = useCallback((next: NgData | null) => {
    dataRef.current = next;
    setData(next);
  }, []);

  // Al cambiar de origen (demo, conectado o nada) se empieza de cero.
  const prevSourceRef = useRef<NgSource | null>(null);
  useEffect(() => {
    if (!prefsReady || prevSourceRef.current === source) return;
    prevSourceRef.current = source;
    commit(source === "demo" ? buildNegocioDemo() : null);
    setNeedsLogin(false);
    setOffline(false);
    setError(null);
  }, [prefsReady, source, commit]);

  // ── Preferencias guardadas (solo cuando hay sesión de estudio) ──

  useEffect(() => {
    if (!available || prefsReady) return;
    let alive = true;
    void (async () => {
      const [l, p, q] = await Promise.all([
        AsyncStorage.getItem(LINKED_KEY),
        AsyncStorage.getItem(PREVIEW_KEY),
        AsyncStorage.getItem(QUEUE_KEY),
      ]);
      // Como el escritorio: con la cuenta del estudio se sincroniza solo con Supabase. Sin red, los
      // cambios esperan en la cola de este teléfono; nunca van a la API vieja de la web.
      const hasSbCrm = mode === "live";
      const secret = await SecureStore.getItemAsync(SECRET_KEY).catch(() => null);
      if (!alive) return;
      supabaseCrmRef.current = hasSbCrm;
      // Con Supabase unificado activo, la sesión del estudio basta (adiós doble login/cookie).
      setLinked(hasSbCrm ? true : l === "1");
      setPreview(hasSbCrm ? false : p === "1");
      setRememberedLogin(Boolean(secret));
      if (hasSbCrm) {
        setPending(countCrmOutbox());
      } else {
        try {
          const ops = q ? (JSON.parse(q) as NgOp[]) : [];
          for (const op of ops) queueRef.current.set(`${op.col}:${op.id}`, op);
          setPending(queueRef.current.size);
        } catch {
          // Una fila ilegible no debe impedir abrir Negocio.
        }
      }
      setPrefsReady(true);
    })();
    return () => {
      alive = false;
    };
  }, [available, prefsReady, mode]);

  const queuePersistTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const persistQueue = useCallback(() => {
    const size = queueRef.current.size;
    setPending((prev) => (prev === size ? prev : size));
    if (queuePersistTimer.current) clearTimeout(queuePersistTimer.current);
    queuePersistTimer.current = setTimeout(() => {
      queuePersistTimer.current = null;
      const ops = [...queueRef.current.values()];
      requestAnimationFrame(() => {
        void AsyncStorage.setItem(QUEUE_KEY, JSON.stringify(ops)).catch(() => {});
      });
    }, 300);
  }, []);

  // ── Caché local SQLite WAL (reemplaza el blob gigante en AsyncStorage) ──

  const cacheTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    if (source !== "live" || !data) return;
    if (cacheTimer.current) clearTimeout(cacheTimer.current);
    const snapshot = data;
    cacheTimer.current = setTimeout(() => {
      cacheTimer.current = null;
      requestAnimationFrame(() => {
        try {
          writeCrmSnapshotToSqlite(snapshot);
        } catch {
          void AsyncStorage.setItem(CACHE_KEY, JSON.stringify(snapshot)).catch(() => {});
        }
      });
    }, 900);
    return () => {
      if (cacheTimer.current) clearTimeout(cacheTimer.current);
    };
  }, [data, source]);

  // ── Envío de la fila ──

  const flushRef = useRef<() => Promise<void>>(async () => {});
  const flush = useCallback(async (): Promise<void> => {
    if (timerRef.current) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    if (sourceRef.current !== "live" || needsLoginRef.current || busyRef.current) return;

    // Modo Supabase unificado (SQLite _outbox -> RPC crm_sync_push)
    if (supabaseCrmRef.current) {
      if (countCrmOutbox() === 0) return;
      busyRef.current = true;
      setSyncing(true);
      try {
        const { pushed, rejected, assignedNumbers } = await pushCrmOutboxToSupabase();
        retryRef.current = 0;
        setOffline(false);
        if (rejected > 0) {
          const first = listRejectedCrm()[0];
          setError(
            `${rejected === 1 ? "Un cambio no se pudo subir" : `${rejected} cambios no se pudieron subir`}${first?.last_error ? `: ${first.last_error}` : "."} Se queda en este teléfono.`,
          );
        }
        if (pushed > 0 && Object.keys(assignedNumbers).length > 0 && dataRef.current) {
          const cur = dataRef.current;
          commit({
            ...cur,
            docs: cur.docs.map((d) =>
              assignedNumbers[d.id] ? { ...d, number: assignedNumbers[d.id] } : d,
            ),
          });
        }
        setLastSyncAt(nowIso());
      } catch {
        setOffline(true);
        retryRef.current = Math.min(retryRef.current + 1, 5);
        const wait = [3000, 6000, 15000, 30000, 60000][retryRef.current - 1] || 60000;
        timerRef.current = setTimeout(() => void flushRef.current(), wait);
      } finally {
        busyRef.current = false;
        setSyncing(false);
        setPending(countCrmOutbox());
      }
      if (countCrmOutbox() > 0 && !timerRef.current) {
        timerRef.current = setTimeout(() => void flushRef.current(), 250);
      }
      return;
    }

    const ops = [...queueRef.current.values()].slice(0, batchRef.current);
    if (!ops.length) return;
    busyRef.current = true;
    setSyncing(true);
    for (const op of ops) queueRef.current.delete(`${op.col}:${op.id}`);
    try {
      const res = await api<{
        saved: { col: string; item: NgItem }[];
        conflicts?: { col: string; item: NgItem }[];
      }>("/crm/batch", { method: "POST", body: { ops } });
      retryRef.current = 0;
      batchRef.current = Math.min(BATCH, batchRef.current * 2);
      setOffline(false);
      const current = dataRef.current;
      if (current) {
        let next = current;
        for (const { col, item } of res.saved || []) {
          if (col === "settings") {
            next = { ...next, settings: item as unknown as NgData["settings"] };
            continue;
          }
          const key = col as NgCol;
          if (!COLLECTIONS.includes(key)) continue;
          // Si mientras tanto se volvió a editar, se queda lo de aquí (irá en el siguiente lote),
          // pero partiendo de la versión que acaba de guardar el servidor: si no, sería un conflicto.
          const queued = queueRef.current.get(`${key}:${item.id}`);
          if (queued) {
            const savedAt = (item as { updatedAt?: string }).updatedAt;
            if (queued.op === "put" && queued.col === "docs" && savedAt) queued.base = savedAt;
            continue;
          }
          next = { ...next, [key]: upsert(next[key] as { id: string }[], item) } as NgData;
        }
        for (const { col, item } of res.conflicts || []) {
          const key = col as NgCol;
          if (!COLLECTIONS.includes(key)) continue;
          next = { ...next, [key]: upsert(next[key] as { id: string }[], item) } as NgData;
          setNotice("Ese documento cambió en otro sitio: se cargó la versión más nueva.");
        }
        commit(next);
      }
      setLastSyncAt(nowIso());
    } catch (e) {
      const status = e instanceof NgHttpError ? e.status : 0;
      if (status === 401) {
        for (const op of ops) if (!queueRef.current.has(`${op.col}:${op.id}`)) queueRef.current.set(`${op.col}:${op.id}`, op);
        needsLoginRef.current = true;
        setNeedsLogin(true);
      } else if (status >= 400 && status < 500 && ![408, 429].includes(status)) {
        if (ops.length === 1) {
          // Un cambio que el servidor nunca va a aceptar: se aparta y sigue lo demás.
          setError(e instanceof Error ? e.message : "El servidor no aceptó un cambio.");
        } else {
          // Los lotes siguientes se parten por la mitad hasta dar con el culpable.
          for (const op of ops) if (!queueRef.current.has(`${op.col}:${op.id}`)) queueRef.current.set(`${op.col}:${op.id}`, op);
          batchRef.current = Math.max(1, Math.floor(ops.length / 2));
        }
      } else {
        for (const op of ops) if (!queueRef.current.has(`${op.col}:${op.id}`)) queueRef.current.set(`${op.col}:${op.id}`, op);
        setOffline(status === 0);
        retryRef.current = Math.min(retryRef.current + 1, 5);
        const wait = [3000, 6000, 15000, 30000, 60000][retryRef.current - 1] || 60000;
        timerRef.current = setTimeout(() => void flushRef.current(), wait);
      }
    } finally {
      busyRef.current = false;
      setSyncing(false);
      persistQueue();
    }
    if (queueRef.current.size && !timerRef.current && !needsLoginRef.current) {
      timerRef.current = setTimeout(() => void flushRef.current(), 250);
    }
  }, [commit, persistQueue]);

  useLayoutEffect(() => {
    flushRef.current = flush;
  }, [flush]);

  const schedule = useCallback(() => {
    persistQueue();
    if (timerRef.current) clearTimeout(timerRef.current);
    timerRef.current = setTimeout(() => void flush(), FLUSH_DELAY);
  }, [flush, persistQueue]);

  // ── Carga ──

  // ── El espacio a la vista (de este teléfono: no se sincroniza) ──
  const [spaceFilter, setSpaceFilterState] = useState<string>(() => {
    try {
      return getSyncMeta(SPACE_FILTER_KEY) || "";
    } catch {
      return "";
    }
  });
  const spaceFilterRef = useRef(spaceFilter);
  const setSpaceFilter = useCallback((id: string) => {
    spaceFilterRef.current = id;
    setSpaceFilterState(id);
    try {
      setSyncMeta(SPACE_FILTER_KEY, id);
    } catch {
      // sin base local: se recuerda solo en esta sesión
    }
  }, []);

  // ── La copia automática del día (como la del escritorio, una vez por día y teléfono) ──
  const backupDayRef = useRef("");
  const runScheduledBackup = useCallback(() => {
    const today = todayIso();
    const current = dataRef.current;
    if (backupDayRef.current === today || !current || sourceRef.current !== "live") return;
    backupDayRef.current = today;
    void scheduledBackup(current).catch(() => {
      // Sin red o sin permiso: se intenta la próxima vez que abra.
      backupDayRef.current = "";
    });
  }, []);

  const loadLive = useCallback(
    async (fromCache: boolean): Promise<void> => {
      setLoading(true);
      try {
        if (fromCache && !dataRef.current) {
          const sqlCached = readCrmSnapshotFromSqlite();
          if (sqlCached) {
            commit(normalize(sqlCached));
          } else {
            const cached = await AsyncStorage.getItem(CACHE_KEY);
            if (cached) {
              const parsed = normalize(JSON.parse(cached));
              commit(parsed);
              try {
                writeCrmSnapshotToSqlite(parsed);
              } catch {
                // sin impacto
              }
            }
          }
        }
        // Supabase: baja (sin pisar lo pendiente), sube la cola y vuelve a bajar lo que añadió el
        // servidor (como los números de factura). El mismo orden que el escritorio.
        if (supabaseCrmRef.current) {
          let pulled = await pullCrmDeltaFromSupabase();
          if (pulled.data) commit(normalize(pulled.data));
          if (countCrmOutbox() > 0) {
            await flush();
            pulled = await pullCrmDeltaFromSupabase();
            if (pulled.data) commit(normalize(pulled.data));
          }
          setNeedsLogin(false);
          needsLoginRef.current = false;
          setOffline(false);
          setError(null);
          setLastSyncAt(nowIso());
          setPending(countCrmOutbox());
          runScheduledBackup();
          return;
        }
        const fetchCrm = () => api<Partial<NgData> & Record<string, unknown>>("/crm");
        let raw: Partial<NgData> & Record<string, unknown>;
        try {
          raw = await fetchCrm();
        } catch (first) {
          // Con la contraseña recordada, la sesión vencida se renueva sola una vez.
          if (!(first instanceof NgHttpError && first.status === 401)) throw first;
          const secret = await SecureStore.getItemAsync(SECRET_KEY).catch(() => null);
          if (!secret) throw first;
          await api("/login", { method: "POST", body: { password: secret } }).catch(() => {
            throw first;
          });
          raw = await fetchCrm();
        }
        let next = normalize(raw, dataRef.current?.pub);
        // Lo que aún espera en la fila manda sobre lo que llegó.
        for (const op of queueRef.current.values()) {
          if (op.col === "settings") {
            if (op.op === "put") next = { ...next, settings: op.item as NgSettings };
            continue;
          }
          const list = next[op.col] as { id: string }[];
          next = {
            ...next,
            [op.col]: op.op === "delete" ? list.filter((x) => x.id !== op.id) : upsert(list, op.item as NgItem),
          } as NgData;
        }
        commit(next);
        setNeedsLogin(false);
        needsLoginRef.current = false;
        setOffline(false);
        setError(null);
        setLastSyncAt(nowIso());
        if (queueRef.current.size) void flush();
      } catch (e) {
        const status = e instanceof NgHttpError ? e.status : 0;
        if (status === 401) {
          setNeedsLogin(true);
          needsLoginRef.current = true;
        } else if (status === 0) {
          setOffline(true);
        } else {
          setError(e instanceof Error ? e.message : "No se pudo cargar Negocio.");
        }
      } finally {
        setLoading(false);
      }
    },
    [commit, flush, runScheduledBackup],
  );

  useEffect(() => {
    if (prefsReady && source === "live") void loadLive(true);
  }, [source, prefsReady, loadLive]);

  // ── Acciones ──

  const connect = useCallback(
    async (password: string, remember: boolean): Promise<void> => {
      const pass = password.trim();
      if (!pass) throw new Error("Escribe la contraseña del panel.");
      try {
        await api("/login", { method: "POST", body: { password: pass } });
      } catch (e) {
        const status = e instanceof NgHttpError ? e.status : 0;
        if (status === 0) throw new Error("Sin conexión con schwarckdev.com. Revisa tu internet.");
        throw e instanceof Error ? e : new Error("No se pudo entrar.");
      }
      if (remember) {
        await SecureStore.setItemAsync(SECRET_KEY, pass).catch(() => {});
        setRememberedLogin(true);
      } else {
        await SecureStore.deleteItemAsync(SECRET_KEY).catch(() => {});
        setRememberedLogin(false);
      }
      await AsyncStorage.multiSet([
        [LINKED_KEY, "1"],
        [PREVIEW_KEY, "0"],
      ]);
      setPreview(false);
      setNeedsLogin(false);
      needsLoginRef.current = false;
      if (linked) {
        await loadLive(false);
      } else {
        commit(null);
        setLinked(true);
      }
      await hapticSuccess();
    },
    [linked, loadLive, commit],
  );

  const disconnect = useCallback(async (): Promise<void> => {
    if (bridgeTimerRef.current) {
      clearTimeout(bridgeTimerRef.current);
      bridgeTimerRef.current = null;
    }
    await api("/logout", { method: "POST", body: {} }).catch(() => {});
    await SecureStore.deleteItemAsync(SECRET_KEY).catch(() => {});
    await AsyncStorage.multiRemove([LINKED_KEY, CACHE_KEY, QUEUE_KEY, PREVIEW_KEY]);
    clearPanelImageCache();
    clearSignedStorage();
    clearBridgeCache();
    queueRef.current.clear();
    setPending(0);
    setRememberedLogin(false);
    setLinked(false);
    setNeedsLogin(false);
    commit(null);
  }, [commit]);

  useEffect(() => registerSignOutCleanup(disconnect), [disconnect]);

  const previewDemo = useCallback(async (on: boolean): Promise<void> => {
    await AsyncStorage.setItem(PREVIEW_KEY, on ? "1" : "0");
    setPreview(on);
  }, []);

  const refresh = useCallback(async (): Promise<void> => {
    if (sourceRef.current === "live") {
      await flush();
      await loadLive(false);
    }
  }, [flush, loadLive]);

  const scheduleBridgeSync = useCallback((delay = 5000) => {
    if (sourceRef.current !== "live") return;
    if (bridgeTimerRef.current) clearTimeout(bridgeTimerRef.current);
    const wait = Math.max(delay, 20_000 - (Date.now() - lastBridgeAtRef.current));
    bridgeTimerRef.current = setTimeout(() => {
      bridgeTimerRef.current = null;
      const snap = dataRef.current;
      if (!snap || sourceRef.current !== "live") return;
      lastBridgeAtRef.current = Date.now();
      void syncBridgeNow(snap).catch(() => {});
    }, wait);
  }, []);

  useEffect(() => {
    return () => {
      if (bridgeTimerRef.current) clearTimeout(bridgeTimerRef.current);
    };
  }, []);

  const refreshPub = useCallback(async (): Promise<boolean> => {
    if (sourceRef.current !== "live" || needsLoginRef.current) return false;
    try {
      const res = await api<{ pub?: Record<string, NgDocPub> | null }>("/crm/pub");
      if (!res.pub || typeof res.pub !== "object") return false;
      const current = dataRef.current;
      if (!current) return false;
      const before = JSON.stringify(current.pub || {});
      const after = JSON.stringify(res.pub);
      if (before === after) return false;
      commit({ ...current, pub: res.pub });
      scheduleBridgeSync(1500);
      return true;
    } catch {
      return false;
    }
  }, [commit, scheduleBridgeSync]);

  // Suscripción Realtime a tablas crm_* cuando el backend unificado Supabase está activo.
  useEffect(() => {
    if (Platform.OS === "web" || source !== "live" || !supabaseCrmRef.current) return;
    let deltaTimer: ReturnType<typeof setTimeout> | null = null;
    const triggerDelta = () => {
      if (deltaTimer) clearTimeout(deltaTimer);
      deltaTimer = setTimeout(() => {
        deltaTimer = null;
        void pullCrmDeltaFromSupabase()
          .then((res) => {
            if (res.changed > 0 && res.data) commit(normalize(res.data));
          })
          .catch(() => {});
      }, 600);
    };
    const channel = supabase
      .channel("crm-delta-mobile")
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_docs" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_doc_events" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_doc_payments" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_projects" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_tasks" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_time_entries" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_leads" }, triggerDelta)
      // Lo que cambia el escritorio en Marketing, Mi negocio y Espacios también llega al momento.
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_posts" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_campaigns" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_brands" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_customers" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_expenses" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_pages" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_settings" }, triggerDelta)
      .on("postgres_changes", { event: "*", schema: "public", table: "crm_spaces" }, triggerDelta)
      .subscribe();
    return () => {
      if (deltaTimer) clearTimeout(deltaTimer);
      void supabase.removeChannel(channel);
    };
  }, [source, commit]);

  // Al volver a la app en primer plano, revisa si algún cliente vio, firmó o rechazó un enlace.
  useEffect(() => {
    if (Platform.OS === "web" || source !== "live") return;
    const sub = AppState.addEventListener("change", (state) => {
      if (state !== "active") return;
      const now = Date.now();
      if (now - lastPubCheckRef.current < 30_000) return;
      lastPubCheckRef.current = now;
      void refreshPub();
    });
    return () => sub.remove();
  }, [source, refreshPub]);

  const put = useCallback(
    (col: NgCol, given: NgItem) => {
      const current = dataRef.current;
      if (!current) return;
      // Como `save_doc` del escritorio: lo nuevo nace en el espacio a la vista (si no trae uno por
      // su proyecto o su marca) y un documento nuevo de un cliente con datos fiscales por espacio
      // lleva los de su espacio.
      let fresh = given;
      if (!(current[col] as { id: string }[]).some((x) => x.id === given.id)) {
        fresh = stampSpace(current, col, given as unknown as Record<string, unknown>, spaceFilterRef.current) as unknown as NgItem;
        if (col === "docs") fresh = withDocBilling(current, fresh as NgDoc);
      }
      // En la demo no hay Worker: se numera aquí igual que allí (FAC-2026-0001).
      const item = sourceRef.current === "demo" && col === "docs" ? numberDemoDoc(fresh as NgDoc, current.docs) : fresh;
      const next = { ...current, [col]: upsert(current[col] as { id: string }[], item) } as NgData;
      commit(next);
      if (sourceRef.current === "live") {
        if (supabaseCrmRef.current) {
          applyLocalCrmMutation(col, "upsert", item.id, item as unknown as Record<string, unknown>);
          setPending(countCrmOutbox());
          if (timerRef.current) clearTimeout(timerRef.current);
          timerRef.current = setTimeout(() => void flush(), FLUSH_DELAY);
        } else {
          const before = (current[col] as { id: string; updatedAt?: string }[]).find((x) => x.id === item.id);
          const op: NgOp = {
            op: "put",
            col,
            id: item.id,
            item,
            ...(col === "docs" && before?.updatedAt ? { base: before.updatedAt } : null),
          };
          queueRef.current.set(`${col}:${item.id}`, op);
          schedule();
        }
        if (col === "docs" || col === "projects" || col === "tasks" || col === "time") {
          scheduleBridgeSync();
        }
      }
    },
    [commit, flush, schedule, scheduleBridgeSync],
  );

  const syncPortalsNow = useCallback(
    async (opts?: { customers?: boolean }): Promise<BridgeSyncResult | null> => {
      const snap = dataRef.current;
      if (!snap || sourceRef.current !== "live") return null;
      lastBridgeAtRef.current = Date.now();
      return syncBridgeNow(snap, {
        customers: opts?.customers,
        putCustomer: (c: NgCustomer) => put("customers", c),
      });
    },
    [put],
  );

  const remove = useCallback(
    (col: NgCol, id: string) => {
      const current = dataRef.current;
      if (!current) return;
      const next = {
        ...current,
        [col]: (current[col] as { id: string }[]).filter((x) => x.id !== id),
      } as NgData;
      commit(next);
      if (sourceRef.current === "live") {
        if (supabaseCrmRef.current) {
          applyLocalCrmMutation(col, "delete", id);
          setPending(countCrmOutbox());
          if (timerRef.current) clearTimeout(timerRef.current);
          timerRef.current = setTimeout(() => void flush(), FLUSH_DELAY);
        } else {
          queueRef.current.set(`${col}:${id}`, { op: "delete", col, id });
          schedule();
        }
        if (col === "docs" || col === "projects" || col === "tasks" || col === "time") {
          scheduleBridgeSync();
        }
      }
    },
    [commit, flush, schedule, scheduleBridgeSync],
  );

  /**
   * Quita un archivo que ya no usa nadie: los de Supabase Storage se borran allí (y su fila de
   * `crm_files`); los del panel viejo (solo `id`), en el panel.
   */
  const deleteFile = useCallback((file: string | { id: string; bucket?: string; path?: string } | null | undefined) => {
    if (sourceRef.current !== "live" || !file) return;
    const ref = typeof file === "string" ? { id: file } : file;
    if (!ref.id) return;
    if (ref.bucket && ref.path) {
      void forgetNgFile({ id: ref.id, bucket: ref.bucket, path: ref.path }).catch(() => {});
      return;
    }
    void api(`/crm/files/${encodeURIComponent(ref.id)}`, { method: "DELETE" }).catch(() => {});
  }, []);

  const uploadFile = useCallback(
    async (file: { uri: string; type: string; name?: string; size?: number }, opts?: NgUploadOpts): Promise<NgUploaded> => {
      const id = ngUid();
      const name = file.name || `${id}.jpg`;
      if (sourceRef.current === "demo") return { id, type: file.type, name, size: 0, localUri: file.uri };
      if (sourceRef.current !== "live") throw new Error("Conecta tu Negocio para subir archivos.");
      if (supabaseCrmRef.current) {
        // Como el escritorio: al bucket `negocio` de Supabase, con su fila en `crm_files`.
        const kind = opts?.kind || (file.type.startsWith("image/") ? "photo" : "attachment");
        try {
          const ref = await uploadNgFile({
            kind,
            name,
            mime: file.type,
            uri: file.uri,
            size: file.size,
            ownerTable: opts?.ownerTable,
            ownerId: opts?.ownerId,
          });
          return { id: ref.id, type: ref.type, name: ref.name, size: ref.size, bucket: ref.bucket, path: ref.path };
        } catch (e) {
          const msg = e instanceof Error ? e.message : "";
          if (/network|conexi/i.test(msg)) throw new Error("Sin conexión: sube la foto cuando vuelvas a tener internet.");
          throw new Error(msg || "No se pudo subir el archivo.");
        }
      }
      let blob: Blob;
      try {
        blob = await (await fetch(file.uri)).blob();
      } catch {
        throw new Error("No se pudo leer la foto.");
      }
      if (blob.size > FILE_BYTES) throw new Error("La foto pasa de 3 MB.");
      let res: Response;
      try {
        res = await fetch(`${API_BASE}/crm/files/${encodeURIComponent(id)}`, {
          method: "PUT",
          credentials: "include",
          headers: { Origin: NEGOCIO_ORIGIN, "Content-Type": file.type },
          body: blob,
        });
      } catch {
        throw new Error("Sin conexión: sube la foto cuando vuelvas a tener internet.");
      }
      if (res.status === 401) {
        needsLoginRef.current = true;
        setNeedsLogin(true);
        throw new Error("La sesión del panel caducó: vuelve a entrar y repite la subida.");
      }
      if (!res.ok) {
        const json = (await res.json().catch(() => ({}))) as { error?: string };
        throw new Error(json.error || "No se pudo subir la foto.");
      }
      return { id, type: file.type, name, size: blob.size };
    },
    [],
  );

  const putSettings = useCallback(
    (settings: NgSettings) => {
      const current = dataRef.current;
      if (!current) return;
      commit({ ...current, settings });
      if (sourceRef.current === "live") {
        if (supabaseCrmRef.current) {
          applyLocalCrmMutation("settings", "upsert", "default", settings as unknown as Record<string, unknown>);
          setPending(countCrmOutbox());
          if (timerRef.current) clearTimeout(timerRef.current);
          timerRef.current = setTimeout(() => void flush(), FLUSH_DELAY);
        } else {
          queueRef.current.set("settings:settings", { op: "put", col: "settings", id: "settings", item: settings });
          schedule();
        }
      }
    },
    [commit, flush, schedule],
  );

  const syncNow = useCallback(async (): Promise<boolean> => {
    if (sourceRef.current !== "live") return sourceRef.current === "demo";
    if (supabaseCrmRef.current) {
      await flushRef.current();
      return countCrmOutbox() === 0;
    }
    const deadline = Date.now() + 20000;
    while (queueRef.current.size && Date.now() < deadline) {
      if (needsLoginRef.current) return false;
      if (busyRef.current) {
        await new Promise((r) => setTimeout(r, 150));
        continue;
      }
      const before = queueRef.current.size;
      await flushRef.current();
      // Falló de red o de servidor: lo pendiente sigue ahí y hay reintento programado.
      if (queueRef.current.size >= before && retryRef.current > 0) return false;
    }
    return queueRef.current.size === 0;
  }, []);

  const peekDoc = useCallback((id: string): NgDoc | null => dataRef.current?.docs.find((d) => d.id === id) || null, []);

  const shareDoc = useCallback(
    async (id: string): Promise<NgDoc> => {
      const doc = dataRef.current?.docs.find((d) => d.id === id);
      if (!doc) throw new Error("No encuentro el documento.");
      if (doc.share?.token) return doc;
      if (sourceRef.current === "demo") {
        const next: NgDoc = {
          ...doc,
          share: { token: `demo-${ngUid()}`, hasPassword: false, expiresAt: 0, createdAt: nowIso() },
          status: doc.status === "draft" ? "sent" : doc.status,
        };
        put("docs", next);
        return next;
      }
      if (sourceRef.current !== "live") throw new Error("Conecta tu Negocio para compartir.");
      if (!(await syncNow())) throw new Error("No se pudo guardar en el panel: revisa la conexión y vuelve a probar.");
      const share = await api<{ token: string; expiresAt: number; hasPassword: boolean; createdAt: string }>("/crm/share", {
        method: "POST",
        body: { docId: id, password: "", days: 0 },
      });
      const fresh = dataRef.current?.docs.find((d) => d.id === id) || doc;
      const next: NgDoc = { ...fresh, share, status: fresh.status === "draft" ? "sent" : fresh.status };
      put("docs", next);
      await syncNow();
      return dataRef.current?.docs.find((d) => d.id === id) || next;
    },
    [put, syncNow],
  );

  // ── Temporizador: solo hay uno, la entrada con `running` ──

  const stopTimer = useCallback((): NgTimeEntry | null => {
    const e = runningEntry(dataRef.current);
    if (!e) return null;
    const ms = elapsedMs(e);
    if (ms < 60000) {
      remove("time", e.id);
      setNotice("Menos de un minuto: no se guardó.");
      return null;
    }
    const saved: NgTimeEntry = {
      ...e,
      running: false,
      end: nowIso(),
      minutes: Math.round(ms / 60000),
      accMs: 0,
      resumedAt: "",
    };
    put("time", saved);
    void hapticSuccess();
    return saved;
  }, [put, remove]);

  const startTimer = useCallback(
    (opts: { projectId?: string; taskId?: string; note?: string } = {}): NgTimeEntry | null => {
      if (!dataRef.current) return null;
      if (runningEntry(dataRef.current)) stopTimer();
      const now = nowIso();
      const entry: NgTimeEntry = {
        id: ngUid(),
        projectId: opts.projectId || "",
        taskId: opts.taskId || "",
        note: opts.note || "",
        date: todayIso(),
        start: now,
        end: "",
        minutes: 0,
        running: true,
        accMs: 0,
        resumedAt: now,
        rate: null,
        billable: true,
        invoiceId: "",
      };
      put("time", entry);
      void hapticTap();
      return entry;
    },
    [put, stopTimer],
  );

  const pauseTimer = useCallback(() => {
    const e = runningEntry(dataRef.current);
    if (!e?.resumedAt) return;
    put("time", { ...e, accMs: elapsedMs(e), resumedAt: "" });
    void hapticTap();
  }, [put]);

  const resumeTimer = useCallback(() => {
    const e = runningEntry(dataRef.current);
    if (!e || e.resumedAt) return;
    put("time", { ...e, resumedAt: nowIso() });
    void hapticTap();
  }, [put]);

  const discardTimer = useCallback(() => {
    const e = runningEntry(dataRef.current);
    if (!e) return;
    remove("time", e.id);
  }, [remove]);

  const takePendingPhoto = useCallback((): PickedPhoto | null => {
    const photo = pendingPhoto;
    setPendingPhoto(null);
    return photo;
  }, [pendingPhoto]);

  const clearNotice = useCallback(() => setNotice(null), []);

  const syncValue = useMemo<NegocioSyncContextValue>(
    () => ({
      syncing,
      pending,
      offline,
      lastSyncAt,
      notice,
      clearNotice,
    }),
    [syncing, pending, offline, lastSyncAt, notice, clearNotice],
  );

  const value = useMemo<NegocioContextValue>(
    () => ({
      available,
      source,
      data,
      loading,
      needsLogin,
      error,
      rememberedLogin,
      connect,
      disconnect,
      previewDemo,
      refresh,
      put,
      remove,
      putSettings,
      spaceFilter,
      setSpaceFilter,
      syncNow,
      peekDoc,
      shareDoc,
      deleteFile,
      uploadFile,
      pendingPhoto,
      takePendingPhoto,
      refreshPub,
      syncPortalsNow,
      startTimer,
      pauseTimer,
      resumeTimer,
      stopTimer,
      discardTimer,
    }),
    [
      available,
      source,
      data,
      loading,
      needsLogin,
      error,
      rememberedLogin,
      connect,
      disconnect,
      previewDemo,
      refresh,
      put,
      remove,
      putSettings,
      spaceFilter,
      setSpaceFilter,
      syncNow,
      peekDoc,
      shareDoc,
      deleteFile,
      uploadFile,
      pendingPhoto,
      takePendingPhoto,
      refreshPub,
      syncPortalsNow,
      startTimer,
      pauseTimer,
      resumeTimer,
      stopTimer,
      discardTimer,
    ],
  );

  return (
    <NegocioContext.Provider value={value}>
      <NegocioSyncContext.Provider value={syncValue}>{children}</NegocioSyncContext.Provider>
    </NegocioContext.Provider>
  );
}

export function useNegocio(): NegocioContextValue {
  const ctx = useContext(NegocioContext);
  if (!ctx) throw new Error("useNegocio debe usarse dentro de NegocioProvider");
  return ctx;
}

/** Hora actual que se pone al día cada segundo mientras `active` (para cronómetros). */
export function useTicker(active: boolean, every = 1000): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    const first = setTimeout(() => setNow(Date.now()), 0);
    const id = setInterval(() => setNow(Date.now()), every);
    return () => {
      clearTimeout(first);
      clearInterval(id);
    };
  }, [active, every]);
  return now;
}
