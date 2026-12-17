import AsyncStorage from "@react-native-async-storage/async-storage";
import type { User } from "@supabase/supabase-js";
import * as Haptics from "expo-haptics";
import * as LocalAuthentication from "expo-local-authentication";
import * as SecureStore from "expo-secure-store";
import * as WebBrowser from "expo-web-browser";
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
import { Uniwind } from "uniwind";

import { runSignOutCleanups } from "./auth-cleanup";
import { buildDemoPortals } from "./demo";
import { todayIso } from "./format";
import type { ImportedContentRow } from "./importers";
import { clearPortalMediaCache, keepLocalPick, uploadPortalFile } from "./portal-media";
import type { PickedPortalFile } from "./portal-media";
import {
  countPortalOutbox,
  enqueuePortalOutbox,
  flushPortalOutbox,
  readPortalCacheFromSqlite,
  writePortalCacheToSqlite,
} from "./sync/portal-offline";
import type { PortalOutboxItem } from "./sync/portal-offline";
import {
  DEFAULT_DND,
  DND_STORAGE_KEY,
  NOTIF_DISMISSED_KEY,
  getDndStatus,
  normalizeDnd,
} from "./notifications";
import type { DndPrefs, DndStatus } from "./notifications";
import {
  isSectionVisible,
  isVisibleContent,
  isVisibleWork,
  memberCan,
  sanitizeDatasetForRole,
  targetRatingMonth,
} from "./portal-perms";
import type { PortalPermKey } from "./portal-perms";
import { safePortalUrl } from "./safe-url";
import { BUCKET, friendlyError, supabase } from "./supabase";
import type {
  ActiveOverlay,
  ChatAttachment,
  ChatRef,
  PortalComment,
  PortalContent,
  PortalContentAsset,
  PortalDataset,
  PortalDocument,
  PortalEntry,
  PortalLead,
  PortalMeeting,
  PortalMetric,
  PortalPost,
  PortalProject,
  PortalRating,
  PortalReport,
  PortalResource,
  PortalSubmission,
  PortalTask,
  PortalTemplate,
  PortalWork,
  ThemePref,
} from "./types";

const THEME_STORAGE_KEY = "schwarck:mobile:theme";
const BIOMETRIC_KEY = "schwarck_mobile_biometric_lock";
const CACHE_PREFIX = "schwarck:mobile:cache:";
const HOME_LAYOUT_PREFIX = "schwarck:mobile:home-layout:";
const HOME_SHORTCUTS_KEY = "schwarck:mobile:home-shortcuts";
const DOCK_LABELS_KEY = "schwarck:mobile:dock-labels";
const NEGOCIO_WIDGET_OFFERED_KEY = "schwarck:mobile:home-negocio-offered";

export const DEFAULT_CLIENT_WIDGETS = [
  "valoracion",
  "chat",
  "informe",
  "resumen",
  "hoy",
  "tablon",
  "aprobar",
  "pedimos",
  "documentos",
  "reunion",
  "proyecto",
  "calendario",
  "ultimo",
  "accesos",
];

export const DEFAULT_STUDIO_WIDGETS = [
  "atencion",
  "negocio",
  "chat",
  "resumen",
  "crear",
  "trabajo",
  "reunion",
  "valoracion",
  "proyecto",
  "accesos",
];

export const DEFAULT_SHORTCUTS = ["chat", "proyecto", "recursos", "reuniones", "informe"];

const CORE_TABLES: [keyof PortalDataset, string, boolean][] = [
  ["posts", "occurred_at", false],
  ["content", "date", true],
  ["resources", "created_at", false],
  ["tasks", "created_at", false],
  ["submissions", "created_at", false],
  ["work", "day", false],
  ["metrics", "month", false],
  ["leads", "date", false],
  ["comments", "created_at", true],
  ["reports", "day", false],
];

const EXTRA_TABLES: [keyof PortalDataset, string, boolean][] = [
  ["projects", "updated_at", false],
  ["documents", "issue_date", false],
  ["meetings", "created_at", false],
  ["ratings", "month", false],
];

/** La portada de una publicación: su primera imagen. */
const coverOf = (assets: PortalContentAsset[]): string | null => {
  const first = assets.find((a) => a.kind !== "video");
  return first?.path || first?.url || null;
};

export type PortalMode = "live" | "demo-client" | "demo-studio";

interface PortalContextValue {
  booting: boolean;
  mode: PortalMode;
  authenticated: boolean;
  studio: boolean;
  can: (perm: PortalPermKey) => boolean;
  sectionVisible: (section: string) => boolean;
  userEmail: string | null;
  userName: string;
  portals: PortalEntry[];
  activeEntry: PortalEntry | null;
  data: PortalDataset | null;
  loadingData: boolean;
  refreshing: boolean;
  offline: boolean;
  pendingOutbox: number;
  flushOfflineQueue: () => Promise<number>;
  error: string | null;
  themePref: ThemePref;
  biometricAvailable: boolean;
  biometricEnabled: boolean;
  locked: boolean;
  unreadCount: number;
  totalPortalAlerts: number;
  dnd: DndPrefs;
  dndStatus: DndStatus;
  mutedCategories: string[];
  homeWidgets: string[];
  homeShortcuts: string[];
  dockShowLabels: boolean;
  setHomeWidgets: (next: string[]) => Promise<void>;
  setHomeShortcuts: (next: string[]) => Promise<void>;
  setDockShowLabels: (show: boolean) => Promise<void>;
  resetHomeConfig: () => Promise<void>;
  updateDnd: (patch: Partial<DndPrefs>) => Promise<void>;
  toggleMutedCategory: (category: string) => Promise<void>;
  openOverlay: (next: ActiveOverlay) => void;
  closeOverlay: () => void;
  signIn: (email: string, password: string) => Promise<void>;
  signOut: () => Promise<void>;
  enterDemo: (asStudio?: boolean) => void;
  selectPortal: (clientId: string, nextOverlay?: ActiveOverlay) => Promise<void>;
  refresh: () => Promise<void>;
  setThemePref: (pref: ThemePref) => Promise<void>;
  setBiometricEnabled: (enabled: boolean) => Promise<boolean>;
  unlockWithBiometrics: () => Promise<boolean>;
  verdictContent: (
    contentId: string,
    verdict: "approved" | "changes" | "rejected",
    note?: string,
  ) => Promise<void>;
  addComment: (
    target: string,
    targetId: string,
    body: string,
    extra?: { attachments?: ChatAttachment[]; refs?: ChatRef[] },
  ) => Promise<void>;
  /** Sube una foto del chat al bucket del portal (en la demo se queda en el teléfono). */
  uploadChatPhoto: (photo: {
    uri: string;
    base64?: string;
    name?: string;
    width?: number;
    height?: number;
  }) => Promise<ChatAttachment>;
  /** La cuenta con la que se entró (para el «escribiendo…» y el «visto» del chat). */
  userId: string | null;
  submitDelivery: (params: {
    taskId?: string | null;
    kind: "message" | "link" | "file" | "video";
    body?: string;
    url?: string;
    file?: PickedPortalFile;
    onProgress?: (ratio: number) => void;
  }) => Promise<void>;
  removeSubmission: (submissionId: string) => Promise<void>;
  markTaskSubmitted: (taskId: string) => Promise<void>;
  markSubmissionSeen: (submissionId: string) => Promise<void>;
  markAllSubmissionsSeen: () => Promise<void>;
  markPortalSeen: () => Promise<void>;
  cycleWorkStatus: (workId: string) => Promise<void>;
  createPost: (params: {
    id?: string;
    title: string;
    body?: string;
    kind?: string;
    link?: string;
    occurred_at?: string;
    pinned?: boolean;
    notify?: boolean;
    /** Aviso programado: la hora a la que se avisa en vez de ahora. */
    notify_at?: string | null;
  }) => Promise<void>;
  removePost: (postId: string) => Promise<void>;
  createWork: (params: {
    id?: string;
    title: string;
    category?: string;
    minutes?: number;
    status?: string;
    day?: string;
    description?: string;
    link?: string;
    notify?: boolean;
    notify_at?: string | null;
  }) => Promise<void>;
  removeWork: (workId: string) => Promise<void>;
  updateClientInfo: (patch: {
    industry?: string;
    website?: string;
    instagram?: string;
    phone?: string;
    address?: string;
    hours?: string;
    description?: string;
  }) => Promise<void>;
  saveReportDay: (params: {
    day: string;
    lines: { title: string; status: string; minutes?: number | null }[];
    author?: string;
    blockers?: string;
    notes?: string;
    notify?: boolean;
    notify_at?: string | null;
  }) => Promise<void>;
  createContent: (params: {
    id?: string;
    title: string;
    date: string;
    time?: string;
    channel?: string;
    channels?: string[];
    format?: string;
    funnel?: string;
    pillar?: string;
    campaign?: string;
    objective?: string;
    cta?: string;
    caption?: string;
    hashtags?: string;
    script?: string;
    duration?: string;
    notes?: string;
    link?: string;
    refs?: { url: string; label?: string }[];
    production?: Record<string, unknown>;
    /** Sus imágenes y vídeos, en orden. Sin decirlo, se quedan los que tenga. */
    media?: ({ file: PickedPortalFile } | { asset: PortalContentAsset })[];
    status?: string;
    notify?: boolean;
  }) => Promise<void>;
  updateContent: (
    contentId: string,
    patch: {
      status?: string;
      date?: string;
      time?: string | null;
      client_verdict?: string | null;
      client_note?: string | null;
      client_verdict_at?: string | null;
    },
  ) => Promise<void>;
  duplicateContent: (contentId: string) => Promise<void>;
  bulkCreateContent: (rows: ImportedContentRow[]) => Promise<number>;
  removeContent: (contentId: string) => Promise<void>;
  createTask: (params: {
    id?: string;
    title: string;
    description?: string;
    due_date?: string;
    priority?: string;
    expects?: string;
    status?: string;
    notify?: boolean;
  }) => Promise<void>;
  removeTask: (taskId: string) => Promise<void>;
  createResource: (params: {
    id?: string;
    title: string;
    kind?: string;
    category?: string;
    description?: string;
    url?: string;
    file?: PickedPortalFile;
    onProgress?: (ratio: number) => void;
    notify?: boolean;
    notify_at?: string | null;
  }) => Promise<void>;
  removeResource: (resourceId: string) => Promise<void>;
  saveLead: (params: {
    id?: string;
    name: string;
    contact?: string;
    source?: string;
    stage?: string;
    value?: number;
    date?: string;
    campaign?: string;
    notes?: string;
  }) => Promise<void>;
  removeLead: (leadId: string) => Promise<void>;
  upsertMetrics: (params: {
    month: string;
    channel?: string;
    reach?: number;
    impressions?: number;
    engagement?: number;
    followers?: number;
    new_followers?: number;
    clicks?: number;
    leads?: number;
    sales?: number;
    spend?: number;
    posts?: number;
  }) => Promise<void>;
  createMeeting: (params: {
    id?: string;
    topic: string;
    mode?: string;
    duration?: number;
    starts_at?: string | null;
    options?: string[];
    link?: string;
    place?: string;
    notes?: string;
    status?: string;
  }) => Promise<void>;
  updateMeeting: (
    meetingId: string,
    patch: {
      status?: string;
      starts_at?: string | null;
      link?: string | null;
      place?: string | null;
      studio_note?: string | null;
      duration?: number;
      mode?: string;
      topic?: string;
      notes?: string | null;
    },
  ) => Promise<void>;
  removeMeeting: (meetingId: string) => Promise<void>;
  saveRating: (params: { score: number; comment?: string }) => Promise<void>;
  openResourceUrl: (url?: string | null, storagePath?: string | null) => Promise<void>;
  loadTemplates: () => Promise<PortalTemplate[]>;
  saveTemplate: (params: {
    kind: "content" | "task";
    name: string;
    data: Record<string, unknown>;
  }) => Promise<PortalTemplate>;
  removeTemplate: (templateId: string) => Promise<void>;
}

type TableKey =
  | "posts"
  | "content"
  | "resources"
  | "tasks"
  | "submissions"
  | "work"
  | "metrics"
  | "leads"
  | "comments"
  | "reports"
  | "projects"
  | "documents"
  | "meetings"
  | "ratings";

const TABLE_SORT: Record<TableKey, [string, boolean]> = {
  posts: ["occurred_at", false],
  content: ["date", true],
  resources: ["created_at", false],
  tasks: ["created_at", false],
  submissions: ["created_at", false],
  work: ["day", false],
  metrics: ["month", false],
  leads: ["date", false],
  comments: ["created_at", true],
  reports: ["day", false],
  projects: ["updated_at", false],
  documents: ["issue_date", false],
  meetings: ["created_at", false],
  ratings: ["month", false],
};

function compareField(a: unknown, b: unknown, asc: boolean): number {
  const sa = a == null ? "" : String(a);
  const sb = b == null ? "" : String(b);
  if (sa === sb) return 0;
  const cmp = sa < sb ? -1 : 1;
  return asc ? cmp : -cmp;
}

function sortRows<T>(rows: T[], col: string, asc: boolean): T[] {
  return [...rows].sort((a, b) =>
    compareField(
      (a as Record<string, unknown>)[col],
      (b as Record<string, unknown>)[col],
      asc,
    ),
  );
}

function shallowEqualRow(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return false;
  const ao = a as Record<string, unknown>;
  const bo = b as Record<string, unknown>;
  const ak = Object.keys(ao);
  const bk = Object.keys(bo);
  if (ak.length !== bk.length) return false;
  for (const k of ak) {
    const av = ao[k];
    const bv = bo[k];
    if (av === bv) continue;
    if (av && bv && typeof av === "object" && typeof bv === "object") {
      if (JSON.stringify(av) !== JSON.stringify(bv)) return false;
      continue;
    }
    return false;
  }
  return true;
}

function upsertRowById<T extends { id: string }>(
  list: T[],
  row: T,
  table: TableKey,
  replaceId?: string,
): T[] {
  const [col, asc] = TABLE_SORT[table];
  const filtered = list.filter((item) => item.id !== row.id && (!replaceId || item.id !== replaceId));
  filtered.push(row);
  return sortRows(filtered, col, asc);
}

const PortalContext = createContext<PortalContextValue | null>(null);
const PortalOverlayContext = createContext<ActiveOverlay>(null);

export function usePortalOverlay(): ActiveOverlay {
  return useContext(PortalOverlayContext);
}

export async function hapticSuccess(): Promise<void> {
  try {
    await Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success);
  } catch {
    // ignore
  }
}

export async function hapticTap(): Promise<void> {
  try {
    await Haptics.selectionAsync();
  } catch {
    // ignore
  }
}

export function PortalProvider({ children }: { children: ReactNode }): JSX.Element {
  const [booting, setBooting] = useState(true);
  const [mode, setMode] = useState<PortalMode>("live");
  const [user, setUser] = useState<User | null>(null);
  const [portals, setPortals] = useState<PortalEntry[]>([]);
  const [activeClientId, setActiveClientId] = useState<string | null>(null);
  const [data, setData] = useState<PortalDataset | null>(null);
  const [loadingData, setLoadingData] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [offline, setOffline] = useState(false);
  const [pendingOutbox, setPendingOutbox] = useState(() => countPortalOutbox());
  const [error, setError] = useState<string | null>(null);
  const [themePref, setThemePrefState] = useState<ThemePref>("system");
  const [biometricAvailable, setBiometricAvailable] = useState(false);
  const [biometricEnabled, setBiometricEnabledState] = useState(false);
  const [locked, setLocked] = useState(false);
  const [overlay, setOverlay] = useState<ActiveOverlay>(null);
  const [clientWidgets, setClientWidgets] = useState<string[]>(DEFAULT_CLIENT_WIDGETS);
  const [studioWidgets, setStudioWidgets] = useState<string[]>(DEFAULT_STUDIO_WIDGETS);
  const [homeShortcuts, setHomeShortcutsState] = useState<string[]>(DEFAULT_SHORTCUTS);
  const [dockShowLabels, setDockShowLabelsState] = useState<boolean>(true);
  const [dnd, setDndState] = useState<DndPrefs>(DEFAULT_DND);
  const [dndTick, setDndTick] = useState(0);
  const dndRef = useRef<DndPrefs>(DEFAULT_DND);

  const demoStoreRef = useRef<Record<string, PortalDataset>>({});
  const realtimeTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const dataRef = useRef<PortalDataset | null>(null);
  const cacheTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingCacheRef = useRef<{ clientId: string; dataset: PortalDataset } | null>(null);
  const needsHydrateAfterUnlockRef = useRef(false);
  const backgroundedAtRef = useRef<number | null>(null);
  const biometricEnabledRef = useRef(false);
  const lockedRef = useRef(false);
  const authActiveRef = useRef(false);

  useLayoutEffect(() => {
    dataRef.current = data;
    biometricEnabledRef.current = biometricEnabled;
    lockedRef.current = locked;
    authActiveRef.current = mode !== "live" || Boolean(user);
    dndRef.current = dnd;
  }, [data, biometricEnabled, locked, mode, user, dnd]);

  useEffect(() => {
    if (!dnd.enabled && !dnd.pausedUntil) return;
    const id = setInterval(() => setDndTick((t) => t + 1), 60_000);
    return () => clearInterval(id);
  }, [dnd.enabled, dnd.pausedUntil]);

  const scheduleCacheWrite = useCallback((clientId: string, next: PortalDataset) => {
    pendingCacheRef.current = { clientId, dataset: next };
    if (cacheTimerRef.current) clearTimeout(cacheTimerRef.current);
    cacheTimerRef.current = setTimeout(() => {
      cacheTimerRef.current = null;
      const pending = pendingCacheRef.current;
      if (!pending) return;
      pendingCacheRef.current = null;
      requestAnimationFrame(() => {
        try {
          writePortalCacheToSqlite(pending.clientId, pending.dataset);
        } catch {
          void AsyncStorage.setItem(
            `${CACHE_PREFIX}${pending.clientId}`,
            JSON.stringify(pending.dataset),
          ).catch(() => {});
        }
      });
    }, 1200);
  }, []);

  useEffect(() => {
    return () => {
      if (cacheTimerRef.current) clearTimeout(cacheTimerRef.current);
    };
  }, []);

  const patchLive = useCallback(
    (fn: (prev: PortalDataset) => PortalDataset) => {
      setData((prev) => {
        if (!prev) return prev;
        const next = fn(prev);
        if (next === prev) return prev;
        dataRef.current = next;
        scheduleCacheWrite(prev.client.id, next);
        return next;
      });
    },
    [scheduleCacheWrite],
  );

  const applyOptimistic = useCallback(
    (fn: (prev: PortalDataset) => PortalDataset): (() => void) => {
      const snap = dataRef.current;
      patchLive(fn);
      return () => {
        if (!snap) return;
        dataRef.current = snap;
        setData(snap);
        scheduleCacheWrite(snap.client.id, snap);
      };
    },
    [patchLive, scheduleCacheWrite],
  );

  const isDemo = mode !== "live";
  const studio =
    mode === "demo-studio" || (mode === "live" && user?.app_metadata?.role === "admin");
  const studioRef = useRef(studio);
  useLayoutEffect(() => {
    studioRef.current = studio;
  }, [studio]);
  const authenticated = isDemo || Boolean(user);
  const homeWidgets = studio ? studioWidgets : clientWidgets;

  const activeEntry = useMemo(
    () => portals.find((p) => p.client.id === activeClientId) ?? portals[0] ?? null,
    [portals, activeClientId],
  );

  const can = useCallback(
    (perm: PortalPermKey): boolean =>
      memberCan(activeEntry?.member, data?.client ?? activeEntry?.client, perm, studio),
    [activeEntry, data?.client, studio],
  );

  const sectionVisible = useCallback(
    (section: string): boolean =>
      isSectionVisible(activeEntry?.member, data?.client ?? activeEntry?.client, section, studio),
    [activeEntry, data?.client, studio],
  );

  const userEmail = isDemo
    ? mode === "demo-studio"
      ? "admin@schwarckdev.com"
      : "laura@cafearoma.com"
    : (user?.email ?? null);

  const userName = activeEntry?.member.name || (studio ? "Schwarck" : userEmail || "Cliente");

  const unreadCount = useMemo(() => {
    if (!data) return 0;
    if (studio) {
      const unseenSubs = data.submissions.filter((s) => !s.seen_at).length;
      const submittedTasks = data.tasks.filter((t) => t.status === "submitted").length;
      const changes = data.content.filter(
        (c) =>
          c.client_verdict === "changes" ||
          c.client_verdict === "rejected" ||
          (c.origin === "client" && c.status === "idea"),
      ).length;
      const reqMeetings = data.meetings.filter((m) => m.status === "requested").length;
      return unseenSubs + submittedTasks + changes + reqMeetings;
    }
    const lastSeen = activeEntry?.member.last_seen_at
      ? new Date(activeEntry.member.last_seen_at).getTime()
      : 0;
    const recentPosts = data.posts.filter(
      (p) => new Date(p.occurred_at).getTime() > lastSeen,
    ).length;
    const reviewPieces = data.content.filter(
      (c) => c.status === "review" && !c.client_verdict,
    ).length;
    const pendingTasks = data.tasks.filter((t) => t.status === "pending").length;
    return recentPosts + reviewPieces + pendingTasks;
  }, [data, studio, activeEntry]);

  const totalPortalAlerts = useMemo(() => {
    if (!studio) return unreadCount;
    let sum = 0;
    for (const p of portals) {
      if (p.client.archived) continue;
      if (p.client.id === activeEntry?.client.id) {
        sum += Math.max(p.alerts || 0, unreadCount);
      } else {
        sum += p.alerts || 0;
      }
    }
    return sum || unreadCount;
  }, [studio, portals, activeEntry?.client.id, unreadCount]);

  const dndStatus = useMemo(() => {
    void dndTick;
    return getDndStatus(dnd);
  }, [dnd, dndTick]);

  const mutedCategories = useMemo(() => {
    const raw = (activeEntry?.member.prefs as { mute?: unknown } | null | undefined)?.mute;
    return Array.isArray(raw) ? raw.filter((x): x is string => typeof x === "string") : [];
  }, [activeEntry?.member.prefs]);

  const openOverlay = useCallback((next: ActiveOverlay) => {
    void hapticTap();
    setOverlay(next);
  }, []);

  const closeOverlay = useCallback(() => {
    setOverlay(null);
  }, []);

  const fetchLivePortals = useCallback(async (u: User): Promise<PortalEntry[]> => {
    const isAdmin = u.app_metadata?.role === "admin";
    if (isAdmin) {
      const [clientsRes, unseenRes, sentRes, askedRes] = await Promise.all([
        supabase.from("portal_clients").select("*").order("archived").order("name"),
        supabase.from("portal_submissions").select("client_id").is("seen_at", null),
        supabase.from("portal_tasks").select("client_id").eq("status", "submitted"),
        supabase.from("portal_meetings").select("client_id").eq("status", "requested"),
      ]);
      if (clientsRes.error) throw new Error(friendlyError(clientsRes.error.message));
      const unseen = unseenRes.data ?? [];
      const sent = sentRes.data ?? [];
      const asked = askedRes.error ? [] : (askedRes.data ?? []);
      const count = (rows: { client_id: string }[], id: string) =>
        rows.filter((r) => r.client_id === id).length;
      return (clientsRes.data ?? []).map((client) => ({
        client,
        member: {
          user_id: u.id,
          name: "Schwarck",
          email: u.email ?? "",
          studio: true,
        },
        alerts: count(unseen, client.id) + count(sent, client.id) + count(asked, client.id),
      }));
    }

    const { data: rows, error: err } = await supabase
      .from("portal_members")
      .select("*, portal_clients(*)")
      .eq("user_id", u.id);
    if (err) throw new Error(friendlyError(err.message));

    return (rows ?? [])
      .filter((r) => r.portal_clients && !r.portal_clients.archived)
      .map((r) => {
        const { portal_clients, ...member } = r;
        return { client: portal_clients, member };
      });
  }, []);

  const fetchLiveDataset = useCallback(
    async (clientId: string, showSpinner: boolean): Promise<void> => {
      if (showSpinner) setLoadingData(true);
      setError(null);

      // Solo leemos el caché local si aún no tenemos este portal en memoria.
      if (!dataRef.current || dataRef.current.client.id !== clientId) {
        try {
          const sqlCached = readPortalCacheFromSqlite(clientId);
          const cached =
            sqlCached ??
            (await AsyncStorage.getItem(`${CACHE_PREFIX}${clientId}`).then((raw) =>
              raw ? (JSON.parse(raw) as PortalDataset) : null,
            ));
          if (cached) {
            if (!sqlCached) writePortalCacheToSqlite(clientId, cached);
            setData((prev) => {
              if (prev && prev.client.id === clientId) return prev;
              const hydrated = sanitizeDatasetForRole(
                { ...cached, ratings: cached.ratings ?? [] },
                studioRef.current,
              );
              dataRef.current = hydrated;
              return hydrated;
            });
          }
        } catch {
          // ignore cache read issues
        }
      }

      try {
        const [clientRes, membersRes, ...tableResults] = await Promise.all([
          supabase.from("portal_clients").select("*").eq("id", clientId).single(),
          supabase.from("portal_members").select("*").eq("client_id", clientId),
          ...CORE_TABLES.map(([t, col, asc]) =>
            supabase
              .from(`portal_${t}`)
              .select("*")
              .eq("client_id", clientId)
              .order(col, { ascending: asc })
              .limit(600),
          ),
          ...EXTRA_TABLES.map(([t, col, asc]) =>
            supabase
              .from(`portal_${t}`)
              .select("*")
              .eq("client_id", clientId)
              .order(col, { ascending: asc })
              .limit(400),
          ),
        ]);

        if (clientRes.error) throw new Error(friendlyError(clientRes.error.message));
        if (membersRes.error) throw new Error(friendlyError(membersRes.error.message));

        const coreRows = tableResults.slice(0, CORE_TABLES.length);
        for (const r of coreRows) {
          if (r.error) throw new Error(friendlyError(r.error.message));
        }

        const extraRows = tableResults.slice(CORE_TABLES.length);

        const next = sanitizeDatasetForRole(
          {
            client: clientRes.data,
            members: membersRes.data ?? [],
            posts: (coreRows[0].data ?? []) as PortalPost[],
            content: (coreRows[1].data ?? []) as PortalContent[],
            resources: (coreRows[2].data ?? []) as PortalResource[],
            tasks: (coreRows[3].data ?? []) as PortalTask[],
            submissions: (coreRows[4].data ?? []) as PortalSubmission[],
            work: (coreRows[5].data ?? []) as PortalWork[],
            metrics: (coreRows[6].data ?? []) as PortalMetric[],
            leads: (coreRows[7].data ?? []) as PortalLead[],
            comments: (coreRows[8].data ?? []) as PortalComment[],
            reports: (coreRows[9].data ?? []) as PortalReport[],
            projects: (extraRows[0].error ? [] : (extraRows[0].data ?? [])) as PortalProject[],
            documents: (extraRows[1].error ? [] : (extraRows[1].data ?? [])) as PortalDocument[],
            meetings: (extraRows[2].error ? [] : (extraRows[2].data ?? [])) as PortalMeeting[],
            ratings: (extraRows[3].error ? [] : (extraRows[3].data ?? [])) as PortalRating[],
            syncedAt: new Date().toISOString(),
          },
          studioRef.current,
        );

        dataRef.current = next;
        setData(next);
        setOffline(false);
        scheduleCacheWrite(clientId, next);
      } catch (e) {
        const msg = e instanceof Error ? e.message : "No se pudo actualizar el portal.";
        setOffline(true);
        setError(msg);
      } finally {
        setLoadingData(false);
        setRefreshing(false);
      }
    },
    [scheduleCacheWrite],
  );

  useEffect(() => {
    let mounted = true;

    async function bootstrap(): Promise<void> {
      try {
        const savedTheme = (await AsyncStorage.getItem(THEME_STORAGE_KEY)) as ThemePref | null;
        if (savedTheme && ["system", "light", "dark"].includes(savedTheme)) {
          if (mounted) setThemePrefState(savedTheme);
          Uniwind.setTheme(savedTheme);
        }

        const [savedClientW, savedStudioW, savedShortcuts, savedDockLabels, savedDnd] = await Promise.all([
          AsyncStorage.getItem(`${HOME_LAYOUT_PREFIX}client`).catch(() => null),
          AsyncStorage.getItem(`${HOME_LAYOUT_PREFIX}studio`).catch(() => null),
          AsyncStorage.getItem(HOME_SHORTCUTS_KEY).catch(() => null),
          AsyncStorage.getItem(DOCK_LABELS_KEY).catch(() => null),
          AsyncStorage.getItem(DND_STORAGE_KEY).catch(() => null),
        ]);
        if (mounted) {
          try {
            if (savedDnd) {
              const parsed = normalizeDnd(JSON.parse(savedDnd));
              setDndState(parsed);
            }
            if (savedClientW) {
              const parsed = JSON.parse(savedClientW);
              if (Array.isArray(parsed) && parsed.length > 0) setClientWidgets(parsed);
            }
            if (savedStudioW) {
              const parsed = JSON.parse(savedStudioW);
              if (Array.isArray(parsed) && parsed.length > 0) {
                // El bloque de Negocio se ofrece una sola vez a quien ya tenía su Inicio ordenado.
                const offered = await AsyncStorage.getItem(NEGOCIO_WIDGET_OFFERED_KEY).catch(() => null);
                let next = parsed as string[];
                if (!offered && !next.includes("negocio")) {
                  const at = Math.max(0, next.indexOf("atencion") + 1);
                  next = [...next.slice(0, at), "negocio", ...next.slice(at)];
                  void AsyncStorage.setItem(`${HOME_LAYOUT_PREFIX}studio`, JSON.stringify(next)).catch(() => {});
                }
                if (!offered) void AsyncStorage.setItem(NEGOCIO_WIDGET_OFFERED_KEY, "1").catch(() => {});
                setStudioWidgets(next);
              }
            }
            if (savedShortcuts) {
              const parsed = JSON.parse(savedShortcuts);
              if (Array.isArray(parsed)) setHomeShortcutsState(parsed);
            }
            if (savedDockLabels === "0" || savedDockLabels === "1") {
              setDockShowLabelsState(savedDockLabels === "1");
            }
          } catch {
            // ignore corrupted storage
          }
        }

        let shouldLock = false;
        if (Platform.OS !== "web") {
          const [hasHw, enrolled, pref] = await Promise.all([
            LocalAuthentication.hasHardwareAsync().catch(() => false),
            LocalAuthentication.isEnrolledAsync().catch(() => false),
            SecureStore.getItemAsync(BIOMETRIC_KEY).catch(() => null),
          ]);
          if (mounted) {
            setBiometricAvailable(hasHw && enrolled);
            const isEnabled = hasHw && enrolled && pref === "1";
            setBiometricEnabledState(isEnabled);
            shouldLock = isEnabled;
          }
        }

        const { data: sessionData } = await supabase.auth.getSession();
        const sessionUser = sessionData.session?.user ?? null;
        if (mounted && sessionUser) {
          studioRef.current = sessionUser.app_metadata?.role === "admin";
          setUser(sessionUser);
          if (shouldLock) {
            // No hidratar datos del cliente en memoria/UI hasta pasar la biometría.
            needsHydrateAfterUnlockRef.current = true;
            setLocked(true);
          } else {
            const list = await fetchLivePortals(sessionUser);
            if (mounted) {
              setPortals(list);
              const serverDnd =
                sessionUser.app_metadata?.role === "admin"
                  ? sessionUser.user_metadata?.dnd
                  : (list[0]?.member.prefs as { dnd?: unknown } | null | undefined)?.dnd;
              if (serverDnd && typeof serverDnd === "object") {
                const normalized = normalizeDnd(serverDnd);
                setDndState(normalized);
                void AsyncStorage.setItem(DND_STORAGE_KEY, JSON.stringify(normalized)).catch(() => {});
              }
              const firstId = list[0]?.client.id ?? null;
              setActiveClientId(firstId);
              if (firstId) {
                await fetchLiveDataset(firstId, true);
              }
            }
          }
        }
      } catch (e) {
        if (mounted) {
          setError(e instanceof Error ? e.message : "Error al iniciar.");
        }
      } finally {
        if (mounted) setBooting(false);
      }
    }

    void bootstrap();

    const { data: authSub } = supabase.auth.onAuthStateChange((_event, session) => {
      if (!mounted) return;
      const nextUser = session?.user ?? null;
      setUser(nextUser);
    });

    return () => {
      mounted = false;
      authSub.subscription.unsubscribe();
    };
  }, [fetchLivePortals, fetchLiveDataset]);

  // Re-bloqueo biométrico al volver desde segundo plano (>= 10 s fuera).
  useEffect(() => {
    if (Platform.OS === "web") return;
    const sub = AppState.addEventListener("change", (nextState) => {
      if (nextState === "background") {
        if (biometricEnabledRef.current && authActiveRef.current) {
          backgroundedAtRef.current = Date.now();
        }
      } else if (nextState === "active") {
        const bgAt = backgroundedAtRef.current;
        backgroundedAtRef.current = null;
        if (
          bgAt !== null &&
          biometricEnabledRef.current &&
          authActiveRef.current &&
          !lockedRef.current &&
          Date.now() - bgAt >= 10_000
        ) {
          setLocked(true);
        }
      }
    });
    return () => sub.remove();
  }, []);

  useEffect(() => {
    if (mode !== "live" || !activeClientId || !user) return;
    const channel = supabase.channel(`mobile-portal-${activeClientId}-${Date.now()}`);
    const watched: TableKey[] = [
      "posts",
      "content",
      "resources",
      "tasks",
      "submissions",
      "work",
      "comments",
      "metrics",
      "leads",
      "reports",
      "projects",
      "documents",
      "meetings",
      "ratings",
    ];
    for (const t of watched) {
      channel.on(
        "postgres_changes",
        {
          event: "*",
          schema: "public",
          table: `portal_${t}`,
          filter: `client_id=eq.${activeClientId}`,
        },
        (payload) => {
          const ev = payload.eventType;
          const nextRow = (payload.new ?? null) as Record<string, unknown> | null;
          const oldRow = (payload.old ?? null) as Record<string, unknown> | null;
          const rowId = typeof nextRow?.id === "string"
            ? nextRow.id
            : typeof oldRow?.id === "string"
              ? oldRow.id
              : null;

          // Parche incremental de una sola fila (evita recargar 16 tablas en cada evento/eco).
          if (rowId && t !== "reports" && t !== "ratings") {
            patchLive((prev) => {
              if (prev.client.id !== activeClientId) return prev;
              const list = prev[t] as unknown as ({ id: string } & Record<string, unknown>)[];
              if (ev === "DELETE") {
                const filtered = list.filter((item) => item.id !== rowId);
                if (filtered.length === list.length) return prev;
                return { ...prev, [t]: filtered } as PortalDataset;
              }
              if (nextRow) {
                const hiddenByRole =
                  (t === "content" &&
                    !isVisibleContent(nextRow as unknown as PortalContent, studioRef.current)) ||
                  (t === "work" &&
                    !isVisibleWork(nextRow as unknown as PortalWork, studioRef.current));
                if (hiddenByRole) {
                  const filtered = list.filter((item) => item.id !== rowId);
                  if (filtered.length === list.length) return prev;
                  return { ...prev, [t]: filtered } as PortalDataset;
                }
                const existing = list.find((item) => item.id === rowId);
                if (existing && shallowEqualRow(existing, nextRow)) return prev;
                const updated = upsertRowById(
                  list,
                  nextRow as { id: string } & Record<string, unknown>,
                  t,
                );
                return { ...prev, [t]: updated } as PortalDataset;
              }
              return prev;
            });
            return;
          }

          // Tablas sin `id` estable (reports por day, ratings por month+user_id) o payload parcial.
          if (t === "reports" && (nextRow?.day || oldRow?.day)) {
            const targetDay = String(nextRow?.day ?? oldRow?.day);
            patchLive((prev) => {
              if (prev.client.id !== activeClientId) return prev;
              if (ev === "DELETE") {
                const filtered = prev.reports.filter((r) => r.day !== targetDay);
                return filtered.length === prev.reports.length ? prev : { ...prev, reports: filtered };
              }
              if (nextRow) {
                const existing = prev.reports.find((r) => r.day === targetDay);
                if (existing && shallowEqualRow(existing, nextRow)) return prev;
                const merged = sortRows(
                  [...prev.reports.filter((r) => r.day !== targetDay), nextRow as unknown as PortalReport],
                  "day",
                  false,
                );
                return { ...prev, reports: merged };
              }
              return prev;
            });
            return;
          }

          if (t === "ratings" && (nextRow?.month || oldRow?.month)) {
            const m = String(nextRow?.month ?? oldRow?.month);
            const uid = String(nextRow?.user_id ?? oldRow?.user_id ?? "");
            patchLive((prev) => {
              if (prev.client.id !== activeClientId) return prev;
              if (ev === "DELETE") {
                const filtered = prev.ratings.filter((r) => !(r.month === m && (!uid || r.user_id === uid)));
                return filtered.length === prev.ratings.length ? prev : { ...prev, ratings: filtered };
              }
              if (nextRow) {
                const existing = prev.ratings.find((r) => r.month === m && r.user_id === uid);
                if (existing && shallowEqualRow(existing, nextRow)) return prev;
                const merged = sortRows(
                  [
                    ...prev.ratings.filter((r) => !(r.month === m && r.user_id === uid)),
                    nextRow as unknown as PortalRating,
                  ],
                  "month",
                  false,
                );
                return { ...prev, ratings: merged };
              }
              return prev;
            });
            return;
          }

          if (realtimeTimerRef.current) clearTimeout(realtimeTimerRef.current);
          realtimeTimerRef.current = setTimeout(() => {
            void fetchLiveDataset(activeClientId, false);
          }, 600);
        },
      );
    }
    channel.subscribe();
    return () => {
      if (realtimeTimerRef.current) clearTimeout(realtimeTimerRef.current);
      void supabase.removeChannel(channel);
    };
  }, [mode, activeClientId, user, fetchLiveDataset, patchLive]);

  const mutateDemo = useCallback((fn: (prev: PortalDataset) => PortalDataset) => {
    setData((prev) => {
      if (!prev) return prev;
      const next = fn(prev);
      demoStoreRef.current[prev.client.id] = next;
      return next;
    });
  }, []);

  const signIn = useCallback(
    async (email: string, password: string): Promise<void> => {
      setError(null);
      const { data: authRes, error: authErr } = await supabase.auth.signInWithPassword({
        email: email.trim(),
        password,
      });
      if (authErr) throw new Error(friendlyError(authErr.message));
      const signedUser = authRes.user;
      studioRef.current = signedUser.app_metadata?.role === "admin";
      setMode("live");
      setUser(signedUser);
      setLocked(false);
      const list = await fetchLivePortals(signedUser);
      setPortals(list);
      const serverDnd =
        signedUser.app_metadata?.role === "admin"
          ? signedUser.user_metadata?.dnd
          : (list[0]?.member.prefs as { dnd?: unknown } | null | undefined)?.dnd;
      if (serverDnd && typeof serverDnd === "object") {
        const normalized = normalizeDnd(serverDnd);
        setDndState(normalized);
        void AsyncStorage.setItem(DND_STORAGE_KEY, JSON.stringify(normalized)).catch(() => {});
      }
      const firstId = list[0]?.client.id ?? null;
      setActiveClientId(firstId);
      if (firstId) {
        await fetchLiveDataset(firstId, true);
      }
      await hapticSuccess();
    },
    [fetchLivePortals, fetchLiveDataset],
  );

  const signOut = useCallback(async (): Promise<void> => {
    void hapticTap();
    setOverlay(null);
    if (cacheTimerRef.current) {
      clearTimeout(cacheTimerRef.current);
      cacheTimerRef.current = null;
    }
    pendingCacheRef.current = null;
    needsHydrateAfterUnlockRef.current = false;
    backgroundedAtRef.current = null;
    if (mode === "live") {
      await supabase.auth.signOut().catch(() => {});
    }
    await runSignOutCleanups();
    clearPortalMediaCache();
    try {
      const keys = await AsyncStorage.getAllKeys();
      const sensitive = keys.filter(
        (k) =>
          k.startsWith(CACHE_PREFIX) ||
          k.startsWith("schwarck_portal_") ||
          k.startsWith("schwarck:chat-read:") ||
          k.startsWith("schwarck:negocio:") ||
          k === DND_STORAGE_KEY ||
          k === NOTIF_DISMISSED_KEY,
      );
      if (sensitive.length) await AsyncStorage.multiRemove(sensitive);
    } catch {
      // ignore storage cleanup errors
    }
    studioRef.current = false;
    demoStoreRef.current = {};
    setMode("live");
    setUser(null);
    setPortals([]);
    setActiveClientId(null);
    setDndState(DEFAULT_DND);
    dataRef.current = null;
    setData(null);
    setLocked(false);
    setError(null);
  }, [mode]);

  const enterDemo = useCallback((asStudio = false): void => {
    void hapticTap();
    const { entries, datasets } = buildDemoPortals(asStudio);
    const cleanedDatasets: Record<string, PortalDataset> = {};
    for (const [k, ds] of Object.entries(datasets)) {
      cleanedDatasets[k] = sanitizeDatasetForRole(ds, asStudio);
    }
    demoStoreRef.current = cleanedDatasets;
    studioRef.current = asStudio;
    setMode(asStudio ? "demo-studio" : "demo-client");
    setPortals(entries);
    const firstId = entries[0]?.client.id ?? null;
    setActiveClientId(firstId);
    const next = firstId ? cleanedDatasets[firstId] : null;
    dataRef.current = next;
    setData(next);
    setOffline(false);
    setError(null);
    setLocked(false);
    setOverlay(null);
  }, []);

  const selectPortal = useCallback(
    async (clientId: string, nextOverlay?: ActiveOverlay): Promise<void> => {
      void hapticTap();
      setActiveClientId(clientId);
      setOverlay(nextOverlay ?? null);
      if (mode !== "live") {
        const next = demoStoreRef.current[clientId] ?? null;
        dataRef.current = next;
        setData(next);
        return;
      }
      // Muestra caché local de inmediato para cambiar de portal sin pantallazo vacío.
      let hydrated = false;
      try {
        const cachedRaw = await AsyncStorage.getItem(`${CACHE_PREFIX}${clientId}`);
        if (cachedRaw) {
          const cached = JSON.parse(cachedRaw) as PortalDataset;
          const next = sanitizeDatasetForRole(
            { ...cached, ratings: cached.ratings ?? [] },
            studioRef.current,
          );
          dataRef.current = next;
          setData(next);
          hydrated = true;
        }
      } catch {
        // ignore
      }
      if (!hydrated) {
        dataRef.current = null;
        setData(null);
      }
      await fetchLiveDataset(clientId, !hydrated);
    },
    [mode, fetchLiveDataset],
  );

  const flushOfflineQueue = useCallback(async (): Promise<number> => {
    if (mode !== "live" || !user?.id) return 0;
    const { flushed, remaining } = await flushPortalOutbox({
      userId: user.id,
      dispatch: async (item: PortalOutboxItem, uploadedPath?: string | null) => {
        const p = item.payload;
        if (item.kind === "comment") {
          const { error: e } = await supabase.from("portal_comments").insert({
            client_id: item.clientId,
            target: p.target,
            target_id: p.targetId,
            body: p.body,
            from_studio: Boolean(p.from_studio),
            author: p.author,
            ...(Array.isArray(p.attachments) && p.attachments.length ? { attachments: p.attachments } : {}),
            ...(Array.isArray(p.refs) && p.refs.length ? { refs: p.refs } : {}),
          });
          if (e) throw new Error(friendlyError(e.message));
        } else if (item.kind === "verdict") {
          const { error: e } = await supabase
            .from("portal_content")
            .update(p.patch as Record<string, unknown>)
            .eq("id", String(p.contentId));
          if (e) throw new Error(friendlyError(e.message));
        } else if (item.kind === "submission") {
          const { error: e } = await supabase.from("portal_submissions").insert({
            client_id: item.clientId,
            task_id: p.task_id ?? null,
            kind: p.kind,
            body: p.body ?? null,
            url: uploadedPath ? null : (p.url ?? null),
            ...(uploadedPath
              ? {
                  storage_path: uploadedPath,
                  file_name: p.file_name ?? null,
                  size: p.size ?? null,
                  mime: p.mime ?? null,
                }
              : {}),
            author: p.author ?? null,
          });
          if (e) throw new Error(friendlyError(e.message));
          if (p.task_id) {
            await supabase
              .from("portal_tasks")
              .update({ status: "submitted", submitted_at: String(p.submitted_at || new Date().toISOString()) })
              .eq("id", String(p.task_id));
          }
        } else if (item.kind === "resource") {
          const { error: e } = await supabase.from("portal_resources").insert({
            ...(p.row as Record<string, unknown>),
            ...(uploadedPath ? { storage_path: uploadedPath, url: null } : {}),
          });
          if (e) throw new Error(friendlyError(e.message));
        }
      },
    });
    setPendingOutbox(remaining);
    if (flushed > 0) setOffline(false);
    return flushed;
  }, [mode, user]);

  // Al volver la app a primer plano, drenar cola offline del Portal si hay pendientes.
  useEffect(() => {
    if (Platform.OS === "web" || mode !== "live") return;
    const sub = AppState.addEventListener("change", (st) => {
      if (st === "active" && countPortalOutbox() > 0) {
        void flushOfflineQueue().then((n) => {
          if (n > 0 && activeClientId) void fetchLiveDataset(activeClientId, false);
        });
      }
    });
    return () => sub.remove();
  }, [mode, flushOfflineQueue, activeClientId, fetchLiveDataset]);

  const refresh = useCallback(async (): Promise<void> => {
    if (!activeClientId) return;
    setRefreshing(true);
    if (mode !== "live") {
      setTimeout(() => {
        setData((prev) => (prev ? { ...prev, syncedAt: new Date().toISOString() } : prev));
        setRefreshing(false);
      }, 300);
      return;
    }
    if (countPortalOutbox() > 0) {
      await flushOfflineQueue().catch(() => {});
    }
    if (user) {
      const list = await fetchLivePortals(user).catch(() => portals);
      setPortals(list);
    }
    await fetchLiveDataset(activeClientId, false);
  }, [activeClientId, mode, user, fetchLivePortals, portals, fetchLiveDataset, flushOfflineQueue]);

  const setThemePref = useCallback(async (pref: ThemePref): Promise<void> => {
    void hapticTap();
    setThemePrefState(pref);
    Uniwind.setTheme(pref);
    void AsyncStorage.setItem(THEME_STORAGE_KEY, pref).catch(() => {});
  }, []);

  const setDockShowLabels = useCallback(async (show: boolean): Promise<void> => {
    void hapticTap();
    setDockShowLabelsState(show);
    void AsyncStorage.setItem(DOCK_LABELS_KEY, show ? "1" : "0").catch(() => {});
  }, []);

  const updateDnd = useCallback(
    async (patch: Partial<DndPrefs>): Promise<void> => {
      void hapticTap();
      const next = normalizeDnd({ ...dndRef.current, ...patch });
      dndRef.current = next;
      setDndState(next);
      setDndTick((t) => t + 1);
      void AsyncStorage.setItem(DND_STORAGE_KEY, JSON.stringify(next)).catch(() => {});

      setPortals((prev) =>
        prev.map((p) => ({
          ...p,
          member: {
            ...p.member,
            prefs: { ...(p.member.prefs || {}), dnd: next },
          },
        })),
      );

      if (mode !== "live" || !user) return;
      if (studio) {
        const { error: err } = await supabase.auth.updateUser({ data: { dnd: next } });
        if (err) throw new Error(friendlyError(err.message));
        return;
      }
      // Cliente: sincroniza prefs.dnd en todos los portales donde participa.
      await Promise.all(
        portals.map((p) =>
          supabase
            .from("portal_members")
            .update({ prefs: { ...(p.member.prefs || {}), dnd: next } })
            .eq("client_id", p.client.id)
            .eq("user_id", user.id),
        ),
      );
    },
    [mode, studio, user, portals],
  );

  const toggleMutedCategory = useCallback(
    async (category: string): Promise<void> => {
      if (!activeEntry || studio) return;
      void hapticTap();
      const prevPrefs = (activeEntry.member.prefs || {}) as Record<string, unknown>;
      const curMute = Array.isArray(prevPrefs.mute)
        ? prevPrefs.mute.filter((x): x is string => typeof x === "string")
        : [];
      const set = new Set(curMute);
      if (set.has(category)) set.delete(category);
      else set.add(category);
      const nextPrefs = { ...prevPrefs, push: true, mute: [...set] };
      setPortals((prev) =>
        prev.map((p) =>
          p.client.id === activeEntry.client.id
            ? { ...p, member: { ...p.member, prefs: nextPrefs } }
            : p,
        ),
      );
      if (mode !== "live" || !user) return;
      const { error: err } = await supabase
        .from("portal_members")
        .update({ prefs: nextPrefs })
        .eq("client_id", activeEntry.client.id)
        .eq("user_id", user.id);
      if (err) throw new Error(friendlyError(err.message));
    },
    [activeEntry, studio, mode, user],
  );

  const unlockWithBiometrics = useCallback(async (): Promise<boolean> => {
    if (Platform.OS === "web") {
      setLocked(false);
      return true;
    }
    const res = await LocalAuthentication.authenticateAsync({
      promptMessage: "Desbloquear portal Schwarck",
      cancelLabel: "Cancelar",
      fallbackLabel: "Usar PIN del teléfono",
    });
    if (res.success) {
      await hapticSuccess();
      setLocked(false);
      if (needsHydrateAfterUnlockRef.current && user) {
        needsHydrateAfterUnlockRef.current = false;
        const list = await fetchLivePortals(user).catch(() => []);
        setPortals(list);
        const serverDnd =
          user.app_metadata?.role === "admin"
            ? user.user_metadata?.dnd
            : (list[0]?.member.prefs as { dnd?: unknown } | null | undefined)?.dnd;
        if (serverDnd && typeof serverDnd === "object") {
          const normalized = normalizeDnd(serverDnd);
          setDndState(normalized);
          void AsyncStorage.setItem(DND_STORAGE_KEY, JSON.stringify(normalized)).catch(() => {});
        }
        const firstId = list[0]?.client.id ?? null;
        setActiveClientId(firstId);
        if (firstId) {
          await fetchLiveDataset(firstId, true);
        }
      }
      return true;
    }
    return false;
  }, [user, fetchLivePortals, fetchLiveDataset]);

  const setBiometricEnabled = useCallback(
    async (enabled: boolean): Promise<boolean> => {
      if (!biometricAvailable || Platform.OS === "web") return false;
      if (enabled) {
        const res = await LocalAuthentication.authenticateAsync({
          promptMessage: "Confirma tu biometría para activar el bloqueo",
          cancelLabel: "Cancelar",
        });
        if (!res.success) return false;
        await SecureStore.setItemAsync(BIOMETRIC_KEY, "1");
        setBiometricEnabledState(true);
        await hapticSuccess();
        return true;
      }
      const res = await LocalAuthentication.authenticateAsync({
        promptMessage: "Confirma tu biometría para desactivar el bloqueo",
        cancelLabel: "Cancelar",
      });
      if (!res.success) return false;
      await SecureStore.deleteItemAsync(BIOMETRIC_KEY).catch(() => {});
      setBiometricEnabledState(false);
      setLocked(false);
      await hapticTap();
      return true;
    },
    [biometricAvailable],
  );

  const verdictContent = useCallback(
    async (
      contentId: string,
      verdict: "approved" | "changes" | "rejected",
      note?: string,
    ): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const nowIso = new Date().toISOString();
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        content: prev.content.map((c) =>
          c.id === contentId
            ? {
                ...c,
                client_verdict: verdict,
                client_verdict_at: nowIso,
                client_verdict_name: userName,
                client_note: note?.trim() || c.client_note || null,
                status: verdict === "approved" ? "approved" : c.status,
              }
            : c,
        ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      // El trigger SQL portal_content_cols permite a clientes solo client_verdict, client_note y client_verdict_at.
      // (La base rellena client_verdict_name / estado automáticamente; enviar columnas restringidas causa 42501.)
      const patch: Record<string, unknown> = {
        client_verdict: verdict,
        client_verdict_at: nowIso,
      };
      if (note?.trim()) patch.client_note = note.trim();
      if (studio) {
        patch.client_verdict_name = userName;
        if (verdict === "approved") patch.status = "approved";
      }
      const { data: saved, error: err } = await supabase
        .from("portal_content")
        .update(patch)
        .eq("id", contentId)
        .select("*")
        .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          content: upsertRowById(prev.content, saved as PortalContent, "content"),
        }));
      }
    },
    [mode, studio, userName, mutateDemo, applyOptimistic, patchLive],
  );

  const addComment = useCallback(
    async (
      target: string,
      targetId: string,
      body: string,
      extra?: { attachments?: ChatAttachment[]; refs?: ChatRef[] },
    ): Promise<void> => {
      const current = dataRef.current;
      const clean = body.trim();
      if (!current || !clean) return;
      const nowIso = new Date().toISOString();
      const attachments = extra?.attachments?.length ? extra.attachments : undefined;
      const refs = extra?.refs?.length ? extra.refs : undefined;
      const tempId = mode !== "live" ? `com-${Date.now()}` : `opt-com-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
      const optimisticComment: PortalComment = {
        id: tempId,
        client_id: current.client.id,
        target,
        target_id: targetId,
        author: userName,
        from_studio: studio,
        body: clean,
        created_at: nowIso,
        attachments: attachments ?? null,
        refs: refs ?? null,
      };
      if (mode !== "live") {
        mutateDemo((prev) => ({ ...prev, comments: [...prev.comments, optimisticComment] }));
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic((prev) => ({
        ...prev,
        comments: [...prev.comments, optimisticComment],
      }));
      void hapticTap();
      const { data: saved, error: err } = await supabase
        .from("portal_comments")
        .insert({
          client_id: current.client.id,
          target,
          target_id: targetId,
          body: clean,
          from_studio: studio,
          author: userName,
          // Solo si hay: así un texto se guarda también en un servidor sin estas columnas.
          ...(attachments ? { attachments } : {}),
          ...(refs ? { refs } : {}),
        })
        .select("*")
        .maybeSingle();
      if (err) {
        if (/network|fetch|sin conexión|timeout|failed/i.test(err.message || "")) {
          enqueuePortalOutbox({
            clientId: current.client.id,
            kind: "comment",
            payload: {
              target,
              targetId,
              body: clean,
              from_studio: studio,
              author: userName,
              attachments: attachments ?? null,
              refs: refs ?? null,
            },
          });
          setPendingOutbox(countPortalOutbox());
          setOffline(true);
          if (dataRef.current) scheduleCacheWrite(current.client.id, dataRef.current);
          return;
        }
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          comments: upsertRowById(prev.comments, saved as PortalComment, "comments", tempId),
        }));
      }
    },
    [mode, studio, userName, mutateDemo, applyOptimistic, patchLive, scheduleCacheWrite],
  );

  const uploadChatPhoto = useCallback(
    async (photo: {
      uri: string;
      base64?: string;
      name?: string;
      width?: number;
      height?: number;
    }): Promise<ChatAttachment> => {
      const current = dataRef.current;
      const meta = {
        name: photo.name || "foto.jpg",
        mime: "image/jpeg",
        width: photo.width,
        height: photo.height,
      };
      // En la demo la foto se queda en el teléfono.
      if (mode !== "live" || !current) return { path: "", uri: photo.uri, ...meta };
      if (!photo.base64) throw new Error("No se pudo leer la foto.");
      const uid = user?.id;
      if (!uid) throw new Error("Inicia sesión para mandar fotos.");
      const bin = atob(photo.base64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      const path = `${current.client.id}/chat/${uid}/${Date.now()}-${Math.random().toString(36).slice(2, 8)}.jpg`;
      const { error: err } = await supabase.storage
        .from(BUCKET)
        .upload(path, bytes.buffer, { contentType: "image/jpeg", upsert: false });
      if (err) throw new Error(friendlyError(err.message));
      // Nunca persistir `uri` local (file://) en la base: todos los dispositivos firman `path`.
      return { path, ...meta };
    },
    [mode, user?.id],
  );

  const submitDelivery = useCallback(
    async ({
      taskId,
      kind,
      body,
      url,
      file,
      onProgress,
    }: {
      taskId?: string | null;
      kind: "message" | "link" | "file" | "video";
      body?: string;
      url?: string;
      file?: PickedPortalFile;
      onProgress?: (ratio: number) => void;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const nowIso = new Date().toISOString();
      const finalKind: "message" | "link" | "file" | "video" = file
        ? file.kind === "video"
          ? "video"
          : "file"
        : kind;
      let storagePath: string | null = null;
      let queuedOfflineMedia = false;
      if (file && mode === "live") {
        const uid = user?.id;
        if (!uid) throw new Error("Inicia sesión para subir archivos.");
        try {
          storagePath = await uploadPortalFile({
            clientId: current.client.id,
            userId: uid,
            folder: "entregas",
            file,
            onProgress,
          });
        } catch (upErr) {
          const msg = upErr instanceof Error ? upErr.message : "";
          if (/network|fetch|sin conexión|timeout|failed/i.test(msg)) {
            queuedOfflineMedia = true;
          } else {
            throw upErr;
          }
        }
      }
      const tempId = mode !== "live" ? `sub-${Date.now()}` : `opt-sub-${Date.now()}`;
      const sub: PortalSubmission = {
        id: tempId,
        client_id: current.client.id,
        task_id: taskId ?? null,
        kind: finalKind,
        body: body?.trim() || null,
        url: file ? null : url?.trim() || null,
        storage_path: storagePath,
        file_name: file?.name || null,
        size: file?.size ?? null,
        mime: file?.mime || null,
        author: userName,
        seen_at: null,
        created_at: nowIso,
      };
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        submissions: [sub, ...prev.submissions],
        tasks: taskId
          ? prev.tasks.map((t) =>
              t.id === taskId ? { ...t, status: "submitted", submitted_at: nowIso } : t,
            )
          : prev.tasks,
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      if (queuedOfflineMedia && file) {
        enqueuePortalOutbox({
          clientId: current.client.id,
          kind: "submission",
          payload: {
            task_id: taskId ?? null,
            kind: finalKind,
            body: body?.trim() || null,
            url: null,
            file_name: file.name,
            size: file.size ?? null,
            mime: file.mime || null,
            author: userName,
            submitted_at: nowIso,
          },
          media: { folder: "entregas", file },
        });
        setPendingOutbox(countPortalOutbox());
        setOffline(true);
        if (dataRef.current) scheduleCacheWrite(current.client.id, dataRef.current);
        return;
      }
      const { data: saved, error: subErr } = await supabase
        .from("portal_submissions")
        .insert({
          client_id: current.client.id,
          task_id: taskId ?? null,
          kind: finalKind,
          body: body?.trim() || null,
          url: file ? null : url?.trim() || null,
          ...(storagePath
            ? {
                storage_path: storagePath,
                file_name: file?.name || null,
                size: file?.size ?? null,
                mime: file?.mime || null,
              }
            : {}),
          author: userName,
        })
        .select("*")
        .maybeSingle();
      if (subErr) {
        if (/network|fetch|sin conexión|timeout|failed/i.test(subErr.message || "")) {
          enqueuePortalOutbox({
            clientId: current.client.id,
            kind: "submission",
            payload: {
              task_id: taskId ?? null,
              kind: finalKind,
              body: body?.trim() || null,
              url: file ? null : url?.trim() || null,
              file_name: file?.name || null,
              size: file?.size ?? null,
              mime: file?.mime || null,
              author: userName,
              submitted_at: nowIso,
            },
            ...(file && !storagePath ? { media: { folder: "entregas" as const, file } } : {}),
          });
          setPendingOutbox(countPortalOutbox());
          setOffline(true);
          if (dataRef.current) scheduleCacheWrite(current.client.id, dataRef.current);
          return;
        }
        if (storagePath) void supabase.storage.from(BUCKET).remove([storagePath]).catch(() => {});
        rollback();
        throw new Error(friendlyError(subErr.message));
      }
      let savedTask: PortalTask | null = null;
      if (taskId) {
        const { data: tRow } = await supabase
          .from("portal_tasks")
          .update({ status: "submitted", submitted_at: nowIso })
          .eq("id", taskId)
          .select("*")
          .maybeSingle();
        if (tRow) savedTask = tRow as PortalTask;
      }
      patchLive((prev) => ({
        ...prev,
        submissions: saved
          ? upsertRowById(prev.submissions, saved as PortalSubmission, "submissions", tempId)
          : prev.submissions,
        tasks: savedTask
          ? upsertRowById(prev.tasks, savedTask, "tasks")
          : prev.tasks,
      }));
    },
    [mode, user?.id, userName, mutateDemo, applyOptimistic, patchLive, scheduleCacheWrite],
  );

  const removeSubmission = useCallback(
    async (submissionId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const target = current.submissions.find((s) => s.id === submissionId);
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        submissions: prev.submissions.filter((s) => s.id !== submissionId),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { error: err } = await supabase
        .from("portal_submissions")
        .delete()
        .eq("id", submissionId);
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (target?.storage_path) {
        void supabase.storage.from(BUCKET).remove([target.storage_path]).catch(() => {});
      }
    },
    [mode, mutateDemo, applyOptimistic],
  );

  const markTaskSubmitted = useCallback(
    async (taskId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const nowIso = new Date().toISOString();
      const nextStatus = studio ? "done" : "submitted";
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        tasks: prev.tasks.map((t) =>
          t.id === taskId
            ? {
                ...t,
                status: nextStatus,
                submitted_at: nextStatus === "submitted" ? nowIso : t.submitted_at,
                done_at: nextStatus === "done" ? nowIso : t.done_at,
              }
            : t,
        ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const patch =
        nextStatus === "done"
          ? { status: "done", done_at: nowIso }
          : { status: "submitted", submitted_at: nowIso };
      const { data: saved, error: err } = await supabase
        .from("portal_tasks")
        .update(patch)
        .eq("id", taskId)
        .select("*")
        .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          tasks: upsertRowById(prev.tasks, saved as PortalTask, "tasks"),
        }));
      }
    },
    [mode, studio, mutateDemo, applyOptimistic, patchLive],
  );

  const markSubmissionSeen = useCallback(
    async (submissionId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const nowIso = new Date().toISOString();
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        submissions: prev.submissions.map((s) =>
          s.id === submissionId ? { ...s, seen_at: nowIso } : s,
        ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { error: err } = await supabase
        .from("portal_submissions")
        .update({ seen_at: nowIso })
        .eq("id", submissionId);
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
    },
    [mode, mutateDemo, applyOptimistic],
  );

  const markAllSubmissionsSeen = useCallback(async (): Promise<void> => {
    const current = dataRef.current;
    if (!current) return;
    const ids = current.submissions.filter((s) => !s.seen_at).map((s) => s.id);
    if (!ids.length) return;
    const nowIso = new Date().toISOString();
    const idSet = new Set(ids);
    const applyLocal = (prev: PortalDataset): PortalDataset => ({
      ...prev,
      submissions: prev.submissions.map((s) => (idSet.has(s.id) ? { ...s, seen_at: nowIso } : s)),
    });
    if (mode !== "live") {
      mutateDemo(applyLocal);
      void hapticSuccess();
      return;
    }
    const rollback = applyOptimistic(applyLocal);
    void hapticSuccess();
    const { error: err } = await supabase
      .from("portal_submissions")
      .update({ seen_at: nowIso })
      .in("id", ids);
    if (err) {
      rollback();
      throw new Error(friendlyError(err.message));
    }
  }, [mode, mutateDemo, applyOptimistic]);

  const markPortalSeen = useCallback(async (): Promise<void> => {
    if (!activeEntry) return;
    const nowIso = new Date().toISOString();
    void hapticTap();
    setPortals((prev) =>
      prev.map((p) =>
        p.client.id === activeEntry.client.id
          ? { ...p, member: { ...p.member, last_seen_at: nowIso } }
          : p,
      ),
    );
    if (mode === "live" && user && !studio) {
      await supabase
        .from("portal_members")
        .update({ last_seen_at: nowIso })
        .eq("client_id", activeEntry.client.id)
        .eq("user_id", user.id);
    }
  }, [activeEntry, mode, user, studio]);

  const cycleWorkStatus = useCallback(
    async (workId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const target = current.work.find((w) => w.id === workId);
      if (!target) return;
      const order = ["planned", "doing", "done"];
      const next = order[(order.indexOf(target.status) + 1) % order.length];
      const nowIso = new Date().toISOString();
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        work: prev.work.map((w) =>
          w.id === workId ? { ...w, status: next, done_at: next === "done" ? nowIso : null } : w,
        ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { data: saved, error: err } = await supabase
        .from("portal_work")
        .update({ status: next, done_at: next === "done" ? nowIso : null })
        .eq("id", workId)
        .select("*")
        .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          work: upsertRowById(prev.work, saved as PortalWork, "work"),
        }));
      }
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  const createPost = useCallback(
    async ({
      id,
      title,
      body,
      kind = "announcement",
      link,
      occurred_at,
      pinned = false,
      notify = true,
      notify_at,
    }: {
      id?: string;
      title: string;
      body?: string;
      kind?: string;
      link?: string;
      occurred_at?: string;
      pinned?: boolean;
      notify?: boolean;
      notify_at?: string | null;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const baseRow = {
        client_id: current.client.id,
        kind,
        title: title.trim(),
        body: body?.trim() || null,
        link: link?.trim() || null,
        pinned,
        notify,
        occurred_at: occurred_at || new Date().toISOString(),
        // Solo si se programó: así la app sigue guardando en un servidor sin la columna.
        ...(notify_at !== undefined ? { notify_at } : {}),
      };
      const tempId = id || (mode !== "live" ? `post-${Date.now()}` : `opt-post-${Date.now()}`);
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        posts: id
          ? prev.posts.map((p) => (p.id === id ? { ...p, ...baseRow } : p))
          : upsertRowById(
              prev.posts,
              {
                id: tempId,
                ...baseRow,
                origin: studio ? "studio" : "client",
                author: userName,
              },
              "posts",
            ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = id
        ? await supabase.from("portal_posts").update(baseRow).eq("id", id).select("*").maybeSingle()
        : await supabase
            .from("portal_posts")
            .insert({
              ...baseRow,
              origin: studio ? "studio" : "client",
              author: userName,
            })
            .select("*")
            .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          posts: upsertRowById(prev.posts, saved as PortalPost, "posts", id ? undefined : tempId),
        }));
      }
    },
    [mode, studio, userName, mutateDemo, applyOptimistic, patchLive],
  );

  const removePost = useCallback(
    async (postId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        posts: prev.posts.filter((p) => p.id !== postId),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { error: err } = await supabase.from("portal_posts").delete().eq("id", postId);
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
    },
    [mode, mutateDemo, applyOptimistic],
  );

  const createWork = useCallback(
    async ({
      id,
      title,
      category,
      minutes,
      status = "done",
      day,
      description,
      link,
      notify = true,
      notify_at,
    }: {
      id?: string;
      title: string;
      category?: string;
      minutes?: number;
      status?: string;
      day?: string;
      description?: string;
      link?: string;
      notify?: boolean;
      notify_at?: string | null;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const nowIso = new Date().toISOString();
      const baseRow = {
        client_id: current.client.id,
        title: title.trim(),
        category: category?.trim() || null,
        minutes: minutes || null,
        status,
        day: day?.trim() || todayIso(),
        description: description?.trim() || null,
        link: link?.trim() || null,
        notify,
        ...(notify_at !== undefined ? { notify_at } : {}),
        done_at: status === "done" ? nowIso : null,
      };
      const tempId = id || (mode !== "live" ? `work-${Date.now()}` : `opt-work-${Date.now()}`);
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        work: id
          ? prev.work.map((w) => (w.id === id ? { ...w, ...baseRow } : w))
          : upsertRowById(prev.work, { id: tempId, ...baseRow, created_at: nowIso }, "work"),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = id
        ? await supabase.from("portal_work").update(baseRow).eq("id", id).select("*").maybeSingle()
        : await supabase
            .from("portal_work")
            .insert({ ...baseRow, created_at: nowIso })
            .select("*")
            .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          work: upsertRowById(prev.work, saved as PortalWork, "work", id ? undefined : tempId),
        }));
      }
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  const removeWork = useCallback(
    async (workId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        work: prev.work.filter((w) => w.id !== workId),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { error: err } = await supabase.from("portal_work").delete().eq("id", workId);
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
    },
    [mode, mutateDemo, applyOptimistic],
  );

  const updateClientInfo = useCallback(
    async (patch: {
      industry?: string;
      website?: string;
      instagram?: string;
      phone?: string;
      address?: string;
      hours?: string;
      description?: string;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const clean = {
        industry: patch.industry?.trim() || null,
        website: patch.website?.trim() || null,
        instagram: patch.instagram?.trim() || null,
        phone: patch.phone?.trim() || null,
        address: patch.address?.trim() || null,
        hours: patch.hours?.trim() || null,
        description: patch.description?.trim() || null,
      };
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        client: { ...prev.client, ...clean },
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = await supabase
        .from("portal_clients")
        .update(clean)
        .eq("id", current.client.id)
        .select("*")
        .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({ ...prev, client: saved }));
      }
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  const saveReportDay = useCallback(
    async ({
      day,
      lines,
      author,
      blockers,
      notes,
      notify = true,
      notify_at,
    }: {
      day: string;
      lines: { title: string; status: string; minutes?: number | null }[];
      author?: string;
      blockers?: string;
      notes?: string;
      notify?: boolean;
      notify_at?: string | null;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const nowIso = new Date().toISOString();
      const targetDay = day?.trim() || todayIso();
      const workRows = lines
        .filter((l) => l.title.trim())
        .map((l) => ({
          client_id: current.client.id,
          title: l.title.trim(),
          status: l.status || "done",
          minutes: l.minutes || null,
          day: targetDay,
          notify,
          ...(notify_at !== undefined ? { notify_at } : {}),
          done_at: l.status === "done" ? nowIso : null,
          created_at: nowIso,
        }));
      const hasNotes = Boolean(author?.trim() || blockers?.trim() || notes?.trim());
      const reportRow = {
        client_id: current.client.id,
        day: targetDay,
        author: author?.trim() || null,
        blockers: blockers?.trim() || null,
        notes: notes?.trim() || null,
        sent_at: new Date().toTimeString().slice(0, 5),
      };
      const stamp = Date.now();
      const tempIds = workRows.map((_, i) =>
        mode !== "live" ? `work-${stamp}-${i}` : `opt-work-${stamp}-${i}`,
      );
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        work: sortRows(
          [...workRows.map((r, i) => ({ id: tempIds[i], ...r })), ...prev.work],
          "day",
          false,
        ),
        reports: hasNotes
          ? sortRows([reportRow, ...prev.reports.filter((r) => r.day !== targetDay)], "day", false)
          : prev.reports,
      });

      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }

      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      let savedWork: PortalWork[] = [];
      if (workRows.length > 0) {
        const { data: inserted, error: err } = await supabase
          .from("portal_work")
          .insert(workRows)
          .select("*");
        if (err) {
          rollback();
          throw new Error(friendlyError(err.message));
        }
        savedWork = (inserted ?? []) as PortalWork[];
      }
      let savedReport: PortalReport | null = null;
      if (hasNotes) {
        const { data: rep, error: rErr } = await supabase
          .from("portal_reports")
          .upsert({ ...reportRow, source: "app" }, { onConflict: "client_id,day" })
          .select("*")
          .maybeSingle();
        if (rErr) {
          rollback();
          throw new Error(friendlyError(rErr.message));
        }
        if (rep) savedReport = rep as PortalReport;
      }
      const tempSet = new Set(tempIds);
      patchLive((prev) => {
        let nextWork = prev.work;
        if (savedWork.length > 0) {
          const savedIds = new Set(savedWork.map((w) => w.id));
          nextWork = sortRows(
            [...savedWork, ...prev.work.filter((w) => !tempSet.has(w.id) && !savedIds.has(w.id))],
            "day",
            false,
          );
        }
        const nextReports = savedReport
          ? sortRows([savedReport, ...prev.reports.filter((r) => r.day !== targetDay)], "day", false)
          : prev.reports;
        return { ...prev, work: nextWork, reports: nextReports };
      });
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  /** Sube lo nuevo (en la demo se queda en el teléfono) y devuelve la lista como se guarda. */
  const uploadContentMedia = useCallback(
    async (media: ({ file: PickedPortalFile } | { asset: PortalContentAsset })[], clientId: string): Promise<PortalContentAsset[]> => {
      // El cliente sube a sus entregas o, si no puede enviar, a su chat: es lo que le dejan las reglas.
      const folder = studio ? "contenido" : can("send") || can("tasks.submit") ? "entregas" : "chat";
      const out: PortalContentAsset[] = [];
      for (const [order, m] of media.entries()) {
        if ("asset" in m) out.push({ ...m.asset, order });
        else {
          const path = mode === "live" && user ? await uploadPortalFile({ clientId, userId: user.id, folder, file: m.file }) : keepLocalPick(m.file.uri);
          out.push({ path, name: m.file.name, kind: m.file.kind === "video" ? "video" : "image", order });
        }
      }
      return out;
    },
    [studio, can, mode, user],
  );

  const createContent = useCallback(
    async ({
      id,
      title,
      date,
      time = "18:00",
      channel = "instagram",
      channels,
      format = "post",
      funnel,
      pillar,
      campaign,
      objective,
      cta,
      caption,
      hashtags,
      script,
      duration,
      notes,
      link,
      refs,
      production,
      media,
      status,
      notify = true,
    }: {
      id?: string;
      title: string;
      date: string;
      time?: string;
      channel?: string;
      channels?: string[];
      format?: string;
      funnel?: string;
      pillar?: string;
      campaign?: string;
      objective?: string;
      cta?: string;
      caption?: string;
      hashtags?: string;
      script?: string;
      duration?: string;
      notes?: string;
      link?: string;
      refs?: { url: string; label?: string }[];
      production?: Record<string, unknown>;
      media?: ({ file: PickedPortalFile } | { asset: PortalContentAsset })[];
      status?: string;
      notify?: boolean;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const assets = media ? await uploadContentMedia(media, current.client.id) : null;
      const chList = channels && channels.length > 0 ? channels : [channel];
      const baseRow = {
        client_id: current.client.id,
        title: title.trim(),
        date: date || todayIso(),
        time: time?.trim() || null,
        channel: chList[0],
        channels: chList,
        format,
        funnel: funnel?.trim() || null,
        pillar: pillar?.trim() || null,
        campaign: campaign?.trim() || null,
        objective: objective?.trim() || null,
        cta: cta?.trim() || null,
        caption: caption?.trim() || null,
        hashtags: hashtags?.trim() || null,
        script: script?.trim() || null,
        duration: duration?.trim() || null,
        notes: notes?.trim() || null,
        link: link?.trim() || null,
        refs: refs && refs.length > 0 ? refs : [],
        production: production && Object.keys(production).length > 0 ? production : {},
        ...(assets ? { assets, image_url: coverOf(assets) } : {}),
        status: status || (studio ? "review" : "idea"),
        notify,
      };
      const tempId = id || (mode !== "live" ? `cnt-${Date.now()}` : `opt-cnt-${Date.now()}`);
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        content: id
          ? sortRows(prev.content.map((c) => (c.id === id ? { ...c, ...baseRow } : c)), "date", true)
          : upsertRowById(
              prev.content,
              {
                id: tempId,
                ...baseRow,
                origin: studio ? "studio" : "client",
                created_at: new Date().toISOString(),
              },
              "content",
            ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = id
        ? await supabase.from("portal_content").update(baseRow).eq("id", id).select("*").maybeSingle()
        : await supabase
            .from("portal_content")
            .insert({
              ...baseRow,
              origin: studio ? "studio" : "client",
              created_at: new Date().toISOString(),
            })
            .select("*")
            .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          content: upsertRowById(
            prev.content,
            saved as PortalContent,
            "content",
            id ? undefined : tempId,
          ),
        }));
      }
    },
    [mode, studio, mutateDemo, applyOptimistic, patchLive, uploadContentMedia],
  );

  const updateContent = useCallback(
    async (
      contentId: string,
      patch: {
        status?: string;
        date?: string;
        time?: string | null;
        client_verdict?: string | null;
        client_note?: string | null;
        client_verdict_at?: string | null;
      },
    ): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        content: sortRows(
          prev.content.map((c) => (c.id === contentId ? { ...c, ...patch } : c)),
          "date",
          true,
        ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { data: saved, error: err } = await supabase
        .from("portal_content")
        .update(patch)
        .eq("id", contentId)
        .select("*")
        .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          content: upsertRowById(prev.content, saved as PortalContent, "content"),
        }));
      }
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  const duplicateContent = useCallback(
    async (contentId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const orig = current.content.find((c) => c.id === contentId);
      if (!orig) return;
      const copyRow = {
        client_id: current.client.id,
        title: `${orig.title} (copia)`.slice(0, 180),
        date: orig.date || todayIso(),
        time: orig.time || null,
        channel: orig.channel || "instagram",
        channels: orig.channels || (orig.channel ? [orig.channel] : ["instagram"]),
        format: orig.format || "post",
        funnel: orig.funnel || null,
        pillar: orig.pillar || null,
        campaign: orig.campaign || null,
        objective: orig.objective || null,
        cta: orig.cta || null,
        caption: orig.caption || null,
        hashtags: orig.hashtags || null,
        script: orig.script || null,
        duration: orig.duration || null,
        notes: orig.notes || null,
        refs: orig.refs || [],
        production: orig.production || {},
        status: "idea",
        origin: studio ? "studio" : "client",
        notify: false,
        created_at: new Date().toISOString(),
      };
      const tempId = mode !== "live" ? `cnt-${Date.now()}` : `opt-cnt-${Date.now()}`;
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        content: upsertRowById(prev.content, { id: tempId, ...copyRow }, "content"),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = await supabase
        .from("portal_content")
        .insert(copyRow)
        .select("*")
        .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          content: upsertRowById(prev.content, saved as PortalContent, "content", tempId),
        }));
      }
    },
    [mode, studio, mutateDemo, applyOptimistic, patchLive],
  );

  const bulkCreateContent = useCallback(
    async (rows: ImportedContentRow[]): Promise<number> => {
      const current = dataRef.current;
      if (!current || !rows.length) return 0;
      const nowIso = new Date().toISOString();
      const payload = rows.map((r) => ({
        client_id: current.client.id,
        title: r.title,
        date: r.date || todayIso(),
        time: r.time || null,
        channel: r.channel || r.channels?.[0] || "instagram",
        channels: r.channels?.length ? r.channels : [r.channel || "instagram"],
        format: r.format || "post",
        status: r.status || "idea",
        funnel: r.funnel || null,
        pillar: r.pillar || null,
        objective: r.objective || null,
        cta: r.cta || null,
        campaign: r.campaign || null,
        caption: r.caption || null,
        hashtags: r.hashtags || null,
        script: r.script || null,
        duration: r.duration || null,
        notes: r.notes || null,
        refs: r.refs?.length ? r.refs : [],
        production: r.production ?? {},
        origin: r.origin || "claude",
        notify: false,
      }));
      const stamp = Date.now();
      const tempIds = payload.map((_, i) =>
        mode !== "live" ? `cnt-imp-${stamp}-${i}` : `opt-cnt-imp-${stamp}-${i}`,
      );
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        content: sortRows(
          [
            ...prev.content,
            ...payload.map((p, i) => ({ ...p, id: tempIds[i], created_at: nowIso })),
          ],
          "date",
          true,
        ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return payload.length;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: savedRows, error: err } = await supabase
        .from("portal_content")
        .insert(payload)
        .select("*");
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (savedRows?.length) {
        const tempSet = new Set(tempIds);
        const savedIds = new Set((savedRows as PortalContent[]).map((r) => r.id));
        patchLive((prev) => ({
          ...prev,
          content: sortRows(
            [
              ...prev.content.filter((c) => !tempSet.has(c.id) && !savedIds.has(c.id)),
              ...(savedRows as PortalContent[]),
            ],
            "date",
            true,
          ),
        }));
      }
      return payload.length;
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  const removeContent = useCallback(
    async (contentId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        content: prev.content.filter((c) => c.id !== contentId),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { error: err } = await supabase.from("portal_content").delete().eq("id", contentId);
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
    },
    [mode, mutateDemo, applyOptimistic],
  );

  const createTask = useCallback(
    async ({
      id,
      title,
      description,
      due_date,
      priority = "normal",
      expects = "file",
      status,
      notify = true,
    }: {
      id?: string;
      title: string;
      description?: string;
      due_date?: string;
      priority?: string;
      expects?: string;
      status?: string;
      notify?: boolean;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const baseRow = {
        client_id: current.client.id,
        title: title.trim(),
        description: description?.trim() || null,
        due_date: due_date?.trim() || null,
        priority,
        expects,
        notify,
        status: status || "pending",
      };
      const tempId = id || (mode !== "live" ? `task-${Date.now()}` : `opt-task-${Date.now()}`);
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        tasks: id
          ? prev.tasks.map((t) => (t.id === id ? { ...t, ...baseRow } : t))
          : upsertRowById(
              prev.tasks,
              { id: tempId, ...baseRow, created_at: new Date().toISOString() },
              "tasks",
            ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = id
        ? await supabase.from("portal_tasks").update(baseRow).eq("id", id).select("*").maybeSingle()
        : await supabase
            .from("portal_tasks")
            .insert({ ...baseRow, created_at: new Date().toISOString() })
            .select("*")
            .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          tasks: upsertRowById(prev.tasks, saved as PortalTask, "tasks", id ? undefined : tempId),
        }));
      }
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  const removeTask = useCallback(
    async (taskId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        tasks: prev.tasks.filter((t) => t.id !== taskId),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { error: err } = await supabase.from("portal_tasks").delete().eq("id", taskId);
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
    },
    [mode, mutateDemo, applyOptimistic],
  );

  const createResource = useCallback(
    async ({
      id,
      title,
      kind = "link",
      category,
      description,
      url,
      file,
      onProgress,
      notify = true,
      notify_at,
    }: {
      id?: string;
      title: string;
      kind?: string;
      category?: string;
      description?: string;
      url?: string;
      file?: PickedPortalFile;
      onProgress?: (ratio: number) => void;
      notify?: boolean;
      notify_at?: string | null;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      let storagePath: string | null = null;
      if (file && mode === "live") {
        const uid = user?.id;
        if (!uid) throw new Error("Inicia sesión para subir archivos.");
        storagePath = await uploadPortalFile({
          clientId: current.client.id,
          userId: uid,
          folder: "recursos",
          file,
          onProgress,
        });
      }
      const finalKind = file ? file.kind : kind;
      const baseRow = {
        client_id: current.client.id,
        title: title.trim(),
        kind: finalKind,
        category: category?.trim() || "General",
        description: description?.trim() || null,
        url: file ? null : url?.trim() || null,
        ...(file
          ? {
              ...(storagePath ? { storage_path: storagePath } : {}),
              file_name: file.name,
              size: file.size ?? null,
              mime: file.mime || null,
            }
          : {}),
        notify,
        ...(notify_at !== undefined ? { notify_at } : {}),
      };
      const tempId = id || (mode !== "live" ? `res-${Date.now()}` : `opt-res-${Date.now()}`);
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        resources: id
          ? prev.resources.map((r) => (r.id === id ? { ...r, ...baseRow } : r))
          : upsertRowById(
              prev.resources,
              {
                id: tempId,
                ...baseRow,
                origin: studio ? "studio" : "client",
                created_at: new Date().toISOString(),
              },
              "resources",
            ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = id
        ? await supabase
            .from("portal_resources")
            .update(baseRow)
            .eq("id", id)
            .select("*")
            .maybeSingle()
        : await supabase
            .from("portal_resources")
            .insert({
              ...baseRow,
              origin: studio ? "studio" : "client",
              created_at: new Date().toISOString(),
            })
            .select("*")
            .maybeSingle();
      if (err) {
        if (storagePath) void supabase.storage.from(BUCKET).remove([storagePath]).catch(() => {});
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          resources: upsertRowById(
            prev.resources,
            saved as PortalResource,
            "resources",
            id ? undefined : tempId,
          ),
        }));
      }
    },
    [mode, studio, user?.id, mutateDemo, applyOptimistic, patchLive],
  );

  const removeResource = useCallback(
    async (resourceId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const target = current.resources.find((r) => r.id === resourceId);
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        resources: prev.resources.filter((r) => r.id !== resourceId),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { error: err } = await supabase.from("portal_resources").delete().eq("id", resourceId);
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (target?.storage_path) {
        void supabase.storage.from(BUCKET).remove([target.storage_path]).catch(() => {});
      }
    },
    [mode, mutateDemo, applyOptimistic],
  );

  const saveLead = useCallback(
    async ({
      id,
      name,
      contact,
      source = "instagram",
      stage = "nuevo",
      value,
      date,
      campaign,
      notes,
    }: {
      id?: string;
      name: string;
      contact?: string;
      source?: string;
      stage?: string;
      value?: number;
      date?: string;
      campaign?: string;
      notes?: string;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const row = {
        client_id: current.client.id,
        name: name.trim(),
        contact: contact?.trim() || null,
        source,
        stage,
        value: value || null,
        campaign: campaign?.trim() || null,
        notes: notes?.trim() || null,
        date: date?.trim() || todayIso(),
      };
      const tempId = id || (mode !== "live" ? `lead-${Date.now()}` : `opt-lead-${Date.now()}`);
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        leads: id
          ? prev.leads.map((l) => (l.id === id ? { ...l, ...row } : l))
          : upsertRowById(prev.leads, { id: tempId, ...row }, "leads"),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = id
        ? await supabase.from("portal_leads").update(row).eq("id", id).select("*").maybeSingle()
        : await supabase.from("portal_leads").insert(row).select("*").maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          leads: upsertRowById(prev.leads, saved as PortalLead, "leads", id ? undefined : tempId),
        }));
      }
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  const removeLead = useCallback(
    async (leadId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        leads: prev.leads.filter((l) => l.id !== leadId),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { error: err } = await supabase.from("portal_leads").delete().eq("id", leadId);
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
    },
    [mode, mutateDemo, applyOptimistic],
  );

  const upsertMetrics = useCallback(
    async (params: {
      month: string;
      channel?: string;
      reach?: number;
      impressions?: number;
      engagement?: number;
      followers?: number;
      new_followers?: number;
      clicks?: number;
      leads?: number;
      sales?: number;
      spend?: number;
      posts?: number;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const month = params.month.length === 7 ? `${params.month}-01` : params.month;
      const channel = params.channel || "total";
      const row = {
        client_id: current.client.id,
        month,
        channel,
        reach: params.reach ?? 0,
        impressions: params.impressions ?? 0,
        engagement: params.engagement ?? 0,
        followers: params.followers ?? 0,
        new_followers: params.new_followers ?? 0,
        clicks: params.clicks ?? 0,
        leads: params.leads ?? 0,
        sales: params.sales ?? 0,
        spend: params.spend ?? 0,
        posts: params.posts ?? 0,
      };
      const tempId = mode !== "live" ? `met-${Date.now()}` : `opt-met-${Date.now()}`;
      const applyLocal = (prev: PortalDataset): PortalDataset => {
        const exists = prev.metrics.some((m) => m.month === month && m.channel === channel);
        return {
          ...prev,
          metrics: sortRows(
            exists
              ? prev.metrics.map((m) =>
                  m.month === month && m.channel === channel ? { ...m, ...row } : m,
                )
              : [{ id: tempId, ...row }, ...prev.metrics],
            "month",
            false,
          ),
        };
      };
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = await supabase
        .from("portal_metrics")
        .upsert(row, { onConflict: "client_id,month,channel" })
        .select("*")
        .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          metrics: sortRows(
            [
              saved as PortalMetric,
              ...prev.metrics.filter(
                (m) => m.id !== (saved as PortalMetric).id && !(m.month === month && m.channel === channel),
              ),
            ],
            "month",
            false,
          ),
        }));
      }
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  const setHomeWidgets = useCallback(
    async (next: string[]): Promise<void> => {
      void hapticTap();
      if (studio) {
        setStudioWidgets(next);
        void AsyncStorage.setItem(`${HOME_LAYOUT_PREFIX}studio`, JSON.stringify(next)).catch(
          () => {},
        );
      } else {
        setClientWidgets(next);
        void AsyncStorage.setItem(`${HOME_LAYOUT_PREFIX}client`, JSON.stringify(next)).catch(
          () => {},
        );
      }
    },
    [studio],
  );

  const setHomeShortcuts = useCallback(async (next: string[]): Promise<void> => {
    void hapticTap();
    setHomeShortcutsState(next);
    void AsyncStorage.setItem(HOME_SHORTCUTS_KEY, JSON.stringify(next)).catch(() => {});
  }, []);

  const resetHomeConfig = useCallback(async (): Promise<void> => {
    void hapticSuccess();
    if (studio) {
      setStudioWidgets(DEFAULT_STUDIO_WIDGETS);
      void AsyncStorage.removeItem(`${HOME_LAYOUT_PREFIX}studio`).catch(() => {});
    } else {
      setClientWidgets(DEFAULT_CLIENT_WIDGETS);
      void AsyncStorage.removeItem(`${HOME_LAYOUT_PREFIX}client`).catch(() => {});
    }
    setHomeShortcutsState(DEFAULT_SHORTCUTS);
    void AsyncStorage.removeItem(HOME_SHORTCUTS_KEY).catch(() => {});
  }, [studio]);

  const createMeeting = useCallback(
    async ({
      id,
      topic,
      mode: m = "video",
      duration = 45,
      starts_at,
      options,
      link,
      place,
      notes,
      status,
    }: {
      id?: string;
      topic: string;
      mode?: string;
      duration?: number;
      starts_at?: string | null;
      options?: string[];
      link?: string;
      place?: string;
      notes?: string;
      status?: string;
    }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const baseRow = {
        client_id: current.client.id,
        topic: topic.trim(),
        mode: m,
        duration: duration || 45,
        starts_at: starts_at || null,
        // portal_meetings.options es timestamptz[] NOT NULL DEFAULT '{}' en Postgres.
        options: options && options.length > 0 ? options : [],
        link: link?.trim() || null,
        place: place?.trim() || null,
        notes: notes?.trim() || null,
      };
      const row = id
        ? baseRow
        : {
            ...baseRow,
            origin: studio ? "studio" : "client",
            author: userName,
            status: status || (studio ? "confirmed" : "requested"),
            created_at: new Date().toISOString(),
          };
      const tempId = id || (mode !== "live" ? `meet-${Date.now()}` : `opt-meet-${Date.now()}`);
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        meetings: id
          ? prev.meetings.map((item) => (item.id === id ? { ...item, ...baseRow } : item))
          : upsertRowById(
              prev.meetings,
              {
                id: tempId,
                ...baseRow,
                origin: studio ? "studio" : "client",
                author: userName,
                status: status || (studio ? "confirmed" : "requested"),
                created_at: new Date().toISOString(),
              },
              "meetings",
            ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = id
        ? await supabase
            .from("portal_meetings")
            .update(baseRow)
            .eq("id", id)
            .select("*")
            .maybeSingle()
        : await supabase.from("portal_meetings").insert(row).select("*").maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          meetings: upsertRowById(
            prev.meetings,
            saved as PortalMeeting,
            "meetings",
            id ? undefined : tempId,
          ),
        }));
      }
    },
    [mode, studio, userName, mutateDemo, applyOptimistic, patchLive],
  );

  const updateMeeting = useCallback(
    async (
      meetingId: string,
      patch: {
        status?: string;
        starts_at?: string | null;
        link?: string | null;
        place?: string | null;
        studio_note?: string | null;
        duration?: number;
        mode?: string;
        topic?: string;
        notes?: string | null;
      },
    ): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        meetings: prev.meetings.map((m) => (m.id === meetingId ? { ...m, ...patch } : m)),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = await supabase
        .from("portal_meetings")
        .update(patch)
        .eq("id", meetingId)
        .select("*")
        .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          meetings: upsertRowById(prev.meetings, saved as PortalMeeting, "meetings"),
        }));
      }
    },
    [mode, mutateDemo, applyOptimistic, patchLive],
  );

  const removeMeeting = useCallback(
    async (meetingId: string): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        meetings: prev.meetings.filter((m) => m.id !== meetingId),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticTap();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticTap();
      const { error: err } = await supabase.from("portal_meetings").delete().eq("id", meetingId);
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
    },
    [mode, mutateDemo, applyOptimistic],
  );

  const saveRating = useCallback(
    async ({ score, comment }: { score: number; comment?: string }): Promise<void> => {
      const current = dataRef.current;
      if (!current) return;
      const month = targetRatingMonth();
      const uid = user?.id || "demo-user";
      const row: PortalRating = {
        client_id: current.client.id,
        month,
        user_id: uid,
        author: userName,
        score,
        comment: comment?.trim() || null,
        created_at: new Date().toISOString(),
      };
      const applyLocal = (prev: PortalDataset): PortalDataset => ({
        ...prev,
        ratings: sortRows(
          [row, ...prev.ratings.filter((r) => !(r.month === month && r.user_id === uid))],
          "month",
          false,
        ),
      });
      if (mode !== "live") {
        mutateDemo(applyLocal);
        void hapticSuccess();
        return;
      }
      const rollback = applyOptimistic(applyLocal);
      void hapticSuccess();
      const { data: saved, error: err } = await supabase
        .from("portal_ratings")
        .upsert(
          {
            client_id: current.client.id,
            month,
            user_id: uid,
            author: userName,
            score,
            comment: comment?.trim() || null,
          },
          { onConflict: "client_id,month,user_id" },
        )
        .select("*")
        .maybeSingle();
      if (err) {
        rollback();
        throw new Error(friendlyError(err.message));
      }
      if (saved) {
        patchLive((prev) => ({
          ...prev,
          ratings: sortRows(
            [
              saved as PortalRating,
              ...prev.ratings.filter((r) => !(r.month === month && r.user_id === uid)),
            ],
            "month",
            false,
          ),
        }));
      }
    },
    [mode, user?.id, userName, mutateDemo, applyOptimistic, patchLive],
  );

  const openResourceUrl = useCallback(
    async (url?: string | null, storagePath?: string | null): Promise<void> => {
      let target = url || "";
      if (!target && storagePath && mode === "live") {
        const { data: signed, error: err } = await supabase.storage
          .from(BUCKET)
          .createSignedUrl(storagePath, 3600);
        if (err) throw new Error(friendlyError(err.message));
        target = signed.signedUrl;
      }
      const safeTarget = safePortalUrl(target);
      if (!safeTarget) return;
      await hapticTap();
      await WebBrowser.openBrowserAsync(safeTarget);
    },
    [mode],
  );

  const loadTemplates = useCallback(async (): Promise<PortalTemplate[]> => {
    if (mode !== "live" || !studio) return [];
    const { data: rows, error: err } = await supabase
      .from("portal_templates")
      .select("id,kind,name,data,created_at")
      .order("created_at", { ascending: false });
    if (err) throw new Error(friendlyError(err.message));
    return (rows ?? []) as PortalTemplate[];
  }, [mode, studio]);

  const saveTemplate = useCallback(
    async ({
      kind,
      name,
      data: tplData,
    }: {
      kind: "content" | "task";
      name: string;
      data: Record<string, unknown>;
    }): Promise<PortalTemplate> => {
      const clean = name.trim().slice(0, 120);
      if (!clean) throw new Error("Ponle un nombre a la plantilla.");
      if (mode !== "live" || !studio) {
        return {
          id: `tpl-${Date.now()}`,
          kind,
          name: clean,
          data: tplData,
          created_at: new Date().toISOString(),
        };
      }
      const { data: row, error: err } = await supabase
        .from("portal_templates")
        .insert({ kind, name: clean, data: tplData })
        .select("id,kind,name,data,created_at")
        .single();
      if (err) throw new Error(friendlyError(err.message));
      return row as PortalTemplate;
    },
    [mode, studio],
  );

  const removeTemplate = useCallback(
    async (templateId: string): Promise<void> => {
      if (mode !== "live" || !studio) return;
      const { error: err } = await supabase
        .from("portal_templates")
        .delete()
        .eq("id", templateId);
      if (err) throw new Error(friendlyError(err.message));
    },
    [mode, studio],
  );

  const chatUserId = user?.id ?? null;

  const value = useMemo<PortalContextValue>(
    () => ({
      booting,
      mode,
      authenticated,
      studio,
      can,
      sectionVisible,
      userEmail,
      userName,
      portals,
      activeEntry,
      data,
      loadingData,
      refreshing,
      offline,
      pendingOutbox,
      flushOfflineQueue,
      error,
      themePref,
      biometricAvailable,
      biometricEnabled,
      locked,
      unreadCount,
      totalPortalAlerts,
      dnd,
      dndStatus,
      mutedCategories,
      homeWidgets,
      homeShortcuts,
      dockShowLabels,
      setHomeWidgets,
      setHomeShortcuts,
      setDockShowLabels,
      resetHomeConfig,
      updateDnd,
      toggleMutedCategory,
      openOverlay,
      closeOverlay,
      signIn,
      signOut,
      enterDemo,
      selectPortal,
      refresh,
      setThemePref,
      setBiometricEnabled,
      unlockWithBiometrics,
      verdictContent,
      addComment,
      uploadChatPhoto,
      userId: chatUserId,
      submitDelivery,
      removeSubmission,
      markTaskSubmitted,
      markSubmissionSeen,
      markAllSubmissionsSeen,
      markPortalSeen,
      cycleWorkStatus,
      createPost,
      removePost,
      createWork,
      removeWork,
      updateClientInfo,
      saveReportDay,
      createContent,
      updateContent,
      duplicateContent,
      bulkCreateContent,
      removeContent,
      createTask,
      removeTask,
      createResource,
      removeResource,
      saveLead,
      removeLead,
      upsertMetrics,
      createMeeting,
      updateMeeting,
      removeMeeting,
      saveRating,
      openResourceUrl,
      loadTemplates,
      saveTemplate,
      removeTemplate,
    }),
    [
      booting,
      mode,
      authenticated,
      studio,
      can,
      sectionVisible,
      userEmail,
      userName,
      portals,
      activeEntry,
      data,
      loadingData,
      refreshing,
      offline,
      pendingOutbox,
      flushOfflineQueue,
      error,
      themePref,
      biometricAvailable,
      biometricEnabled,
      locked,
      unreadCount,
      totalPortalAlerts,
      dnd,
      dndStatus,
      mutedCategories,
      homeWidgets,
      homeShortcuts,
      dockShowLabels,
      setHomeWidgets,
      setHomeShortcuts,
      setDockShowLabels,
      resetHomeConfig,
      updateDnd,
      toggleMutedCategory,
      openOverlay,
      closeOverlay,
      signIn,
      signOut,
      enterDemo,
      selectPortal,
      refresh,
      setThemePref,
      setBiometricEnabled,
      unlockWithBiometrics,
      verdictContent,
      addComment,
      uploadChatPhoto,
      chatUserId,
      submitDelivery,
      removeSubmission,
      markTaskSubmitted,
      markSubmissionSeen,
      markAllSubmissionsSeen,
      markPortalSeen,
      cycleWorkStatus,
      createPost,
      removePost,
      createWork,
      removeWork,
      updateClientInfo,
      saveReportDay,
      createContent,
      updateContent,
      duplicateContent,
      bulkCreateContent,
      removeContent,
      createTask,
      removeTask,
      createResource,
      removeResource,
      saveLead,
      removeLead,
      upsertMetrics,
      createMeeting,
      updateMeeting,
      removeMeeting,
      saveRating,
      openResourceUrl,
      loadTemplates,
      saveTemplate,
      removeTemplate,
    ],
  );

  return (
    <PortalContext.Provider value={value}>
      <PortalOverlayContext.Provider value={overlay}>{children}</PortalOverlayContext.Provider>
    </PortalContext.Provider>
  );
}

export function usePortal(): PortalContextValue {
  const ctx = useContext(PortalContext);
  if (!ctx) {
    throw new Error("usePortal must be used inside PortalProvider");
  }
  return ctx;
}
