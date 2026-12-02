import AsyncStorage from "@react-native-async-storage/async-storage";
import type { User } from "@supabase/supabase-js";
import * as Haptics from "expo-haptics";
import * as LocalAuthentication from "expo-local-authentication";
import * as SecureStore from "expo-secure-store";
import * as WebBrowser from "expo-web-browser";
import type { JSX, ReactNode } from "react";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { Platform } from "react-native";
import { Uniwind } from "uniwind";

import { buildDemoPortals } from "./demo";
import { todayIso } from "./format";
import type { ImportedContentRow } from "./importers";
import { BUCKET, friendlyError, supabase } from "./supabase";
import type {
  ActiveOverlay,
  ChatAttachment,
  ChatRef,
  PortalComment,
  PortalContent,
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

export type PortalMode = "live" | "demo-client" | "demo-studio";

interface PortalContextValue {
  booting: boolean;
  mode: PortalMode;
  authenticated: boolean;
  studio: boolean;
  userEmail: string | null;
  userName: string;
  portals: PortalEntry[];
  activeEntry: PortalEntry | null;
  data: PortalDataset | null;
  loadingData: boolean;
  refreshing: boolean;
  offline: boolean;
  error: string | null;
  themePref: ThemePref;
  biometricAvailable: boolean;
  biometricEnabled: boolean;
  locked: boolean;
  overlay: ActiveOverlay;
  unreadCount: number;
  homeWidgets: string[];
  homeShortcuts: string[];
  dockShowLabels: boolean;
  setHomeWidgets: (next: string[]) => Promise<void>;
  setHomeShortcuts: (next: string[]) => Promise<void>;
  setDockShowLabels: (show: boolean) => Promise<void>;
  resetHomeConfig: () => Promise<void>;
  openOverlay: (next: ActiveOverlay) => void;
  closeOverlay: () => void;
  signIn: (email: string, password: string) => Promise<void>;
  signOut: () => Promise<void>;
  enterDemo: (asStudio?: boolean) => void;
  selectPortal: (clientId: string) => Promise<void>;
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
    kind: "message" | "link";
    body?: string;
    url?: string;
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
}

const PortalContext = createContext<PortalContextValue | null>(null);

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

  const demoStoreRef = useRef<Record<string, PortalDataset>>({});
  const realtimeTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const isDemo = mode !== "live";
  const studio =
    mode === "demo-studio" || (mode === "live" && user?.app_metadata?.role === "admin");
  const authenticated = isDemo || Boolean(user);
  const homeWidgets = studio ? studioWidgets : clientWidgets;

  const activeEntry = useMemo(
    () => portals.find((p) => p.client.id === activeClientId) ?? portals[0] ?? null,
    [portals, activeClientId],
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

      try {
        const cachedRaw = await AsyncStorage.getItem(`${CACHE_PREFIX}${clientId}`);
        if (cachedRaw) {
          const cached = JSON.parse(cachedRaw) as PortalDataset;
          setData((prev) => prev ?? { ...cached, ratings: cached.ratings ?? [] });
        }
      } catch {
        // ignore cache read issues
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

        const next: PortalDataset = {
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
        };

        setData(next);
        setOffline(false);
        await AsyncStorage.setItem(`${CACHE_PREFIX}${clientId}`, JSON.stringify(next)).catch(
          () => {},
        );
      } catch (e) {
        const msg = e instanceof Error ? e.message : "No se pudo actualizar el portal.";
        setOffline(true);
        setError(msg);
      } finally {
        setLoadingData(false);
        setRefreshing(false);
      }
    },
    [],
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

        const [savedClientW, savedStudioW, savedShortcuts, savedDockLabels] = await Promise.all([
          AsyncStorage.getItem(`${HOME_LAYOUT_PREFIX}client`).catch(() => null),
          AsyncStorage.getItem(`${HOME_LAYOUT_PREFIX}studio`).catch(() => null),
          AsyncStorage.getItem(HOME_SHORTCUTS_KEY).catch(() => null),
          AsyncStorage.getItem(DOCK_LABELS_KEY).catch(() => null),
        ]);
        if (mounted) {
          try {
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
            if (isEnabled) setLocked(true);
          }
        }

        const { data: sessionData } = await supabase.auth.getSession();
        const sessionUser = sessionData.session?.user ?? null;
        if (mounted && sessionUser) {
          setUser(sessionUser);
          const list = await fetchLivePortals(sessionUser);
          if (mounted) {
            setPortals(list);
            const firstId = list[0]?.client.id ?? null;
            setActiveClientId(firstId);
            if (firstId) {
              await fetchLiveDataset(firstId, true);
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

  useEffect(() => {
    if (mode !== "live" || !activeClientId || !user) return;
    const channel = supabase.channel(`mobile-portal-${activeClientId}-${Date.now()}`);
    const watched = ["posts", "content", "resources", "tasks", "submissions", "work", "comments"];
    for (const t of watched) {
      channel.on(
        "postgres_changes",
        {
          event: "*",
          schema: "public",
          table: `portal_${t}`,
          filter: `client_id=eq.${activeClientId}`,
        },
        () => {
          if (realtimeTimerRef.current) clearTimeout(realtimeTimerRef.current);
          realtimeTimerRef.current = setTimeout(() => {
            void fetchLiveDataset(activeClientId, false);
          }, 450);
        },
      );
    }
    channel.subscribe();
    return () => {
      if (realtimeTimerRef.current) clearTimeout(realtimeTimerRef.current);
      void supabase.removeChannel(channel);
    };
  }, [mode, activeClientId, user, fetchLiveDataset]);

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
      setMode("live");
      setUser(signedUser);
      setLocked(false);
      const list = await fetchLivePortals(signedUser);
      setPortals(list);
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
    await hapticTap();
    setOverlay(null);
    if (mode === "live") {
      await supabase.auth.signOut().catch(() => {});
    }
    setMode("live");
    setUser(null);
    setPortals([]);
    setActiveClientId(null);
    setData(null);
    setLocked(false);
    setError(null);
  }, [mode]);

  const enterDemo = useCallback((asStudio = false): void => {
    void hapticTap();
    const { entries, datasets } = buildDemoPortals(asStudio);
    demoStoreRef.current = datasets;
    setMode(asStudio ? "demo-studio" : "demo-client");
    setPortals(entries);
    const firstId = entries[0]?.client.id ?? null;
    setActiveClientId(firstId);
    setData(firstId ? datasets[firstId] : null);
    setOffline(false);
    setError(null);
    setLocked(false);
    setOverlay(null);
  }, []);

  const selectPortal = useCallback(
    async (clientId: string): Promise<void> => {
      await hapticTap();
      setActiveClientId(clientId);
      setOverlay(null);
      if (mode !== "live") {
        setData(demoStoreRef.current[clientId] ?? null);
        return;
      }
      setData(null);
      await fetchLiveDataset(clientId, true);
    },
    [mode, fetchLiveDataset],
  );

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
    if (user) {
      const list = await fetchLivePortals(user).catch(() => portals);
      setPortals(list);
    }
    await fetchLiveDataset(activeClientId, false);
  }, [activeClientId, mode, user, fetchLivePortals, portals, fetchLiveDataset]);

  const setThemePref = useCallback(async (pref: ThemePref): Promise<void> => {
    await hapticTap();
    setThemePrefState(pref);
    Uniwind.setTheme(pref);
    await AsyncStorage.setItem(THEME_STORAGE_KEY, pref).catch(() => {});
  }, []);

  const setDockShowLabels = useCallback(async (show: boolean): Promise<void> => {
    await hapticTap();
    setDockShowLabelsState(show);
    await AsyncStorage.setItem(DOCK_LABELS_KEY, show ? "1" : "0").catch(() => {});
  }, []);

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
      return true;
    }
    return false;
  }, []);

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
      if (!data) return;
      const nowIso = new Date().toISOString();
      if (mode !== "live") {
        mutateDemo((prev) => ({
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
        }));
        await hapticSuccess();
        return;
      }
      const patch: Record<string, unknown> = {
        client_verdict: verdict,
        client_verdict_at: nowIso,
        client_verdict_name: userName,
      };
      if (note?.trim()) patch.client_note = note.trim();
      if (verdict === "approved") patch.status = "approved";
      const { error: err } = await supabase.from("portal_content").update(patch).eq("id", contentId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, userName, mutateDemo, fetchLiveDataset],
  );

  const addComment = useCallback(
    async (
      target: string,
      targetId: string,
      body: string,
      extra?: { attachments?: ChatAttachment[]; refs?: ChatRef[] },
    ): Promise<void> => {
      const clean = body.trim();
      if (!data || !clean) return;
      const nowIso = new Date().toISOString();
      const attachments = extra?.attachments?.length ? extra.attachments : undefined;
      const refs = extra?.refs?.length ? extra.refs : undefined;
      if (mode !== "live") {
        const comment: PortalComment = {
          id: `com-${Date.now()}`,
          client_id: data.client.id,
          target,
          target_id: targetId,
          author: userName,
          from_studio: studio,
          body: clean,
          created_at: nowIso,
          attachments: attachments ?? null,
          refs: refs ?? null,
        };
        mutateDemo((prev) => ({ ...prev, comments: [...prev.comments, comment] }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase.from("portal_comments").insert({
        client_id: data.client.id,
        target,
        target_id: targetId,
        body: clean,
        from_studio: studio,
        author: userName,
        // Solo si hay: así un texto se guarda también en un servidor sin estas columnas.
        ...(attachments ? { attachments } : {}),
        ...(refs ? { refs } : {}),
      });
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, studio, userName, mutateDemo, fetchLiveDataset],
  );

  const uploadChatPhoto = useCallback(
    async (photo: {
      uri: string;
      base64?: string;
      name?: string;
      width?: number;
      height?: number;
    }): Promise<ChatAttachment> => {
      const meta = {
        name: photo.name || "foto.jpg",
        mime: "image/jpeg",
        width: photo.width,
        height: photo.height,
      };
      // En la demo la foto se queda en el teléfono.
      if (mode !== "live" || !data) return { path: "", uri: photo.uri, ...meta };
      if (!photo.base64) throw new Error("No se pudo leer la foto.");
      const uid = user?.id;
      if (!uid) throw new Error("Inicia sesión para mandar fotos.");
      const bin = atob(photo.base64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      const path = `${data.client.id}/chat/${uid}/${Date.now()}-${Math.random().toString(36).slice(2, 8)}.jpg`;
      const { error: err } = await supabase.storage
        .from(BUCKET)
        .upload(path, bytes.buffer, { contentType: "image/jpeg", upsert: false });
      if (err) throw new Error(friendlyError(err.message));
      return { path, uri: photo.uri, ...meta };
    },
    [mode, data, user?.id],
  );

  const submitDelivery = useCallback(
    async ({
      taskId,
      kind,
      body,
      url,
    }: {
      taskId?: string | null;
      kind: "message" | "link";
      body?: string;
      url?: string;
    }): Promise<void> => {
      if (!data) return;
      const nowIso = new Date().toISOString();
      if (mode !== "live") {
        const sub: PortalSubmission = {
          id: `sub-${Date.now()}`,
          client_id: data.client.id,
          task_id: taskId ?? null,
          kind,
          body: body?.trim() || null,
          url: url?.trim() || null,
          author: userName,
          seen_at: null,
          created_at: nowIso,
        };
        mutateDemo((prev) => ({
          ...prev,
          submissions: [sub, ...prev.submissions],
          tasks: taskId
            ? prev.tasks.map((t) =>
                t.id === taskId ? { ...t, status: "submitted", submitted_at: nowIso } : t,
              )
            : prev.tasks,
        }));
        await hapticSuccess();
        return;
      }
      const { error: subErr } = await supabase.from("portal_submissions").insert({
        client_id: data.client.id,
        task_id: taskId ?? null,
        kind,
        body: body?.trim() || null,
        url: url?.trim() || null,
        author: userName,
      });
      if (subErr) throw new Error(friendlyError(subErr.message));
      if (taskId) {
        await supabase
          .from("portal_tasks")
          .update({ status: "submitted", submitted_at: nowIso })
          .eq("id", taskId);
      }
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, userName, mutateDemo, fetchLiveDataset],
  );

  const removeSubmission = useCallback(
    async (submissionId: string): Promise<void> => {
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          submissions: prev.submissions.filter((s) => s.id !== submissionId),
        }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase
        .from("portal_submissions")
        .delete()
        .eq("id", submissionId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const markTaskSubmitted = useCallback(
    async (taskId: string): Promise<void> => {
      if (!data) return;
      const nowIso = new Date().toISOString();
      const nextStatus = studio ? "done" : "submitted";
      if (mode !== "live") {
        mutateDemo((prev) => ({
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
        }));
        await hapticSuccess();
        return;
      }
      const patch =
        nextStatus === "done"
          ? { status: "done", done_at: nowIso }
          : { status: "submitted", submitted_at: nowIso };
      const { error: err } = await supabase.from("portal_tasks").update(patch).eq("id", taskId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, studio, mutateDemo, fetchLiveDataset],
  );

  const markSubmissionSeen = useCallback(
    async (submissionId: string): Promise<void> => {
      if (!data) return;
      const nowIso = new Date().toISOString();
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          submissions: prev.submissions.map((s) =>
            s.id === submissionId ? { ...s, seen_at: nowIso } : s,
          ),
        }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase
        .from("portal_submissions")
        .update({ seen_at: nowIso })
        .eq("id", submissionId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const markAllSubmissionsSeen = useCallback(async (): Promise<void> => {
    if (!data) return;
    const ids = data.submissions.filter((s) => !s.seen_at).map((s) => s.id);
    if (!ids.length) return;
    const nowIso = new Date().toISOString();
    if (mode !== "live") {
      mutateDemo((prev) => ({
        ...prev,
        submissions: prev.submissions.map((s) =>
          ids.includes(s.id) ? { ...s, seen_at: nowIso } : s,
        ),
      }));
      await hapticSuccess();
      return;
    }
    const { error: err } = await supabase
      .from("portal_submissions")
      .update({ seen_at: nowIso })
      .in("id", ids);
    if (err) throw new Error(friendlyError(err.message));
    await hapticSuccess();
    await fetchLiveDataset(data.client.id, false);
  }, [data, mode, mutateDemo, fetchLiveDataset]);

  const markPortalSeen = useCallback(async (): Promise<void> => {
    if (!activeEntry) return;
    const nowIso = new Date().toISOString();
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
    await hapticTap();
  }, [activeEntry, mode, user, studio]);

  const cycleWorkStatus = useCallback(
    async (workId: string): Promise<void> => {
      if (!data) return;
      const target = data.work.find((w) => w.id === workId);
      if (!target) return;
      const order = ["planned", "doing", "done"];
      const next = order[(order.indexOf(target.status) + 1) % order.length];
      const nowIso = new Date().toISOString();
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          work: prev.work.map((w) =>
            w.id === workId ? { ...w, status: next, done_at: next === "done" ? nowIso : null } : w,
          ),
        }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase
        .from("portal_work")
        .update({ status: next, done_at: next === "done" ? nowIso : null })
        .eq("id", workId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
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
      if (!data) return;
      const baseRow = {
        client_id: data.client.id,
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
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          posts: id
            ? prev.posts.map((p) => (p.id === id ? { ...p, ...baseRow } : p))
            : [
                {
                  id: `post-${Date.now()}`,
                  ...baseRow,
                  origin: studio ? "studio" : "client",
                  author: userName,
                },
                ...prev.posts,
              ],
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = id
        ? await supabase.from("portal_posts").update(baseRow).eq("id", id)
        : await supabase.from("portal_posts").insert({
            ...baseRow,
            origin: studio ? "studio" : "client",
            author: userName,
          });
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, studio, userName, mutateDemo, fetchLiveDataset],
  );

  const removePost = useCallback(
    async (postId: string): Promise<void> => {
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({ ...prev, posts: prev.posts.filter((p) => p.id !== postId) }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase.from("portal_posts").delete().eq("id", postId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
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
      if (!data) return;
      const nowIso = new Date().toISOString();
      const baseRow = {
        client_id: data.client.id,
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
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          work: id
            ? prev.work.map((w) => (w.id === id ? { ...w, ...baseRow } : w))
            : [{ id: `work-${Date.now()}`, ...baseRow, created_at: nowIso }, ...prev.work],
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = id
        ? await supabase.from("portal_work").update(baseRow).eq("id", id)
        : await supabase.from("portal_work").insert({ ...baseRow, created_at: nowIso });
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const removeWork = useCallback(
    async (workId: string): Promise<void> => {
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({ ...prev, work: prev.work.filter((w) => w.id !== workId) }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase.from("portal_work").delete().eq("id", workId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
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
      if (!data) return;
      const clean = {
        industry: patch.industry?.trim() || null,
        website: patch.website?.trim() || null,
        instagram: patch.instagram?.trim() || null,
        phone: patch.phone?.trim() || null,
        address: patch.address?.trim() || null,
        hours: patch.hours?.trim() || null,
        description: patch.description?.trim() || null,
      };
      if (mode !== "live") {
        mutateDemo((prev) => ({ ...prev, client: { ...prev.client, ...clean } }));
        await hapticSuccess();
        return;
      }
      const { error: err } = await supabase
        .from("portal_clients")
        .update(clean)
        .eq("id", data.client.id);
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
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
      if (!data) return;
      const nowIso = new Date().toISOString();
      const targetDay = day?.trim() || todayIso();
      const workRows = lines
        .filter((l) => l.title.trim())
        .map((l) => ({
          client_id: data.client.id,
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
        client_id: data.client.id,
        day: targetDay,
        author: author?.trim() || null,
        blockers: blockers?.trim() || null,
        notes: notes?.trim() || null,
        sent_at: new Date().toTimeString().slice(0, 5),
      };

      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          work: [
            ...workRows.map((r, i) => ({ id: `work-${Date.now()}-${i}`, ...r })),
            ...prev.work,
          ],
          reports: hasNotes
            ? [reportRow, ...prev.reports.filter((r) => r.day !== targetDay)]
            : prev.reports,
        }));
        await hapticSuccess();
        return;
      }

      if (workRows.length > 0) {
        const { error: err } = await supabase.from("portal_work").insert(workRows);
        if (err) throw new Error(friendlyError(err.message));
      }
      if (hasNotes) {
        const { error: rErr } = await supabase
          .from("portal_reports")
          .upsert({ ...reportRow, source: "app" }, { onConflict: "client_id,day" });
        if (rErr) throw new Error(friendlyError(rErr.message));
      }
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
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
      status?: string;
      notify?: boolean;
    }): Promise<void> => {
      if (!data) return;
      const chList = channels && channels.length > 0 ? channels : [channel];
      const baseRow = {
        client_id: data.client.id,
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
        status: status || (studio ? "review" : "idea"),
        notify,
      };
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          content: id
            ? prev.content.map((c) => (c.id === id ? { ...c, ...baseRow } : c))
            : [
                {
                  id: `cnt-${Date.now()}`,
                  ...baseRow,
                  origin: studio ? "studio" : "client",
                  created_at: new Date().toISOString(),
                },
                ...prev.content,
              ],
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = id
        ? await supabase.from("portal_content").update(baseRow).eq("id", id)
        : await supabase.from("portal_content").insert({
            ...baseRow,
            origin: studio ? "studio" : "client",
            created_at: new Date().toISOString(),
          });
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, studio, mutateDemo, fetchLiveDataset],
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
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          content: prev.content.map((c) => (c.id === contentId ? { ...c, ...patch } : c)),
        }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase
        .from("portal_content")
        .update(patch)
        .eq("id", contentId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const duplicateContent = useCallback(
    async (contentId: string): Promise<void> => {
      if (!data) return;
      const orig = data.content.find((c) => c.id === contentId);
      if (!orig) return;
      const copyRow = {
        client_id: data.client.id,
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
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          content: [{ id: `cnt-${Date.now()}`, ...copyRow }, ...prev.content],
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = await supabase.from("portal_content").insert(copyRow);
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, studio, mutateDemo, fetchLiveDataset],
  );

  const bulkCreateContent = useCallback(
    async (rows: ImportedContentRow[]): Promise<number> => {
      if (!data || !rows.length) return 0;
      const nowIso = new Date().toISOString();
      const payload = rows.map((r) => ({
        client_id: data.client.id,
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
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          content: [
            ...prev.content,
            ...payload.map((p, i) => ({
              ...p,
              id: `cnt-imp-${Date.now()}-${i}`,
              created_at: nowIso,
            })),
          ],
        }));
        await hapticSuccess();
        return payload.length;
      }
      const { error: err } = await supabase.from("portal_content").insert(payload);
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
      return payload.length;
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const removeContent = useCallback(
    async (contentId: string): Promise<void> => {
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          content: prev.content.filter((c) => c.id !== contentId),
        }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase.from("portal_content").delete().eq("id", contentId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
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
      if (!data) return;
      const baseRow = {
        client_id: data.client.id,
        title: title.trim(),
        description: description?.trim() || null,
        due_date: due_date?.trim() || null,
        priority,
        expects,
        notify,
        status: status || "pending",
      };
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          tasks: id
            ? prev.tasks.map((t) => (t.id === id ? { ...t, ...baseRow } : t))
            : [{ id: `task-${Date.now()}`, ...baseRow, created_at: new Date().toISOString() }, ...prev.tasks],
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = id
        ? await supabase.from("portal_tasks").update(baseRow).eq("id", id)
        : await supabase.from("portal_tasks").insert({ ...baseRow, created_at: new Date().toISOString() });
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const removeTask = useCallback(
    async (taskId: string): Promise<void> => {
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          tasks: prev.tasks.filter((t) => t.id !== taskId),
        }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase.from("portal_tasks").delete().eq("id", taskId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const createResource = useCallback(
    async ({
      id,
      title,
      kind = "link",
      category,
      description,
      url,
      notify = true,
      notify_at,
    }: {
      id?: string;
      title: string;
      kind?: string;
      category?: string;
      description?: string;
      url?: string;
      notify?: boolean;
      notify_at?: string | null;
    }): Promise<void> => {
      if (!data) return;
      const baseRow = {
        client_id: data.client.id,
        title: title.trim(),
        kind,
        category: category?.trim() || "General",
        description: description?.trim() || null,
        url: url?.trim() || null,
        notify,
        ...(notify_at !== undefined ? { notify_at } : {}),
      };
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          resources: id
            ? prev.resources.map((r) => (r.id === id ? { ...r, ...baseRow } : r))
            : [
                {
                  id: `res-${Date.now()}`,
                  ...baseRow,
                  origin: studio ? "studio" : "client",
                  created_at: new Date().toISOString(),
                },
                ...prev.resources,
              ],
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = id
        ? await supabase.from("portal_resources").update(baseRow).eq("id", id)
        : await supabase.from("portal_resources").insert({
            ...baseRow,
            origin: studio ? "studio" : "client",
            created_at: new Date().toISOString(),
          });
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, studio, mutateDemo, fetchLiveDataset],
  );

  const removeResource = useCallback(
    async (resourceId: string): Promise<void> => {
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          resources: prev.resources.filter((r) => r.id !== resourceId),
        }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase.from("portal_resources").delete().eq("id", resourceId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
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
      if (!data) return;
      const row = {
        client_id: data.client.id,
        name: name.trim(),
        contact: contact?.trim() || null,
        source,
        stage,
        value: value || null,
        campaign: campaign?.trim() || null,
        notes: notes?.trim() || null,
        date: date?.trim() || todayIso(),
      };
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          leads: id
            ? prev.leads.map((l) => (l.id === id ? { ...l, ...row } : l))
            : [{ id: `lead-${Date.now()}`, ...row }, ...prev.leads],
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = id
        ? await supabase.from("portal_leads").update(row).eq("id", id)
        : await supabase.from("portal_leads").insert(row);
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const removeLead = useCallback(
    async (leadId: string): Promise<void> => {
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          leads: prev.leads.filter((l) => l.id !== leadId),
        }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase.from("portal_leads").delete().eq("id", leadId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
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
      if (!data) return;
      const month = params.month.length === 7 ? `${params.month}-01` : params.month;
      const channel = params.channel || "total";
      const row = {
        client_id: data.client.id,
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
      if (mode !== "live") {
        mutateDemo((prev) => {
          const exists = prev.metrics.some((m) => m.month === month && m.channel === channel);
          return {
            ...prev,
            metrics: exists
              ? prev.metrics.map((m) =>
                  m.month === month && m.channel === channel ? { ...m, ...row } : m,
                )
              : [{ id: `met-${Date.now()}`, ...row }, ...prev.metrics],
          };
        });
        await hapticSuccess();
        return;
      }
      const { error: err } = await supabase
        .from("portal_metrics")
        .upsert(row, { onConflict: "client_id,month,channel" });
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const setHomeWidgets = useCallback(
    async (next: string[]): Promise<void> => {
      await hapticTap();
      if (studio) {
        setStudioWidgets(next);
        await AsyncStorage.setItem(`${HOME_LAYOUT_PREFIX}studio`, JSON.stringify(next)).catch(
          () => {},
        );
      } else {
        setClientWidgets(next);
        await AsyncStorage.setItem(`${HOME_LAYOUT_PREFIX}client`, JSON.stringify(next)).catch(
          () => {},
        );
      }
    },
    [studio],
  );

  const setHomeShortcuts = useCallback(async (next: string[]): Promise<void> => {
    await hapticTap();
    setHomeShortcutsState(next);
    await AsyncStorage.setItem(HOME_SHORTCUTS_KEY, JSON.stringify(next)).catch(() => {});
  }, []);

  const resetHomeConfig = useCallback(async (): Promise<void> => {
    await hapticSuccess();
    if (studio) {
      setStudioWidgets(DEFAULT_STUDIO_WIDGETS);
      await AsyncStorage.removeItem(`${HOME_LAYOUT_PREFIX}studio`).catch(() => {});
    } else {
      setClientWidgets(DEFAULT_CLIENT_WIDGETS);
      await AsyncStorage.removeItem(`${HOME_LAYOUT_PREFIX}client`).catch(() => {});
    }
    setHomeShortcutsState(DEFAULT_SHORTCUTS);
    await AsyncStorage.removeItem(HOME_SHORTCUTS_KEY).catch(() => {});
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
      if (!data) return;
      const baseRow = {
        client_id: data.client.id,
        topic: topic.trim(),
        mode: m,
        duration: duration || 45,
        starts_at: starts_at || null,
        options: options && options.length > 0 ? options : null,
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
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          meetings: id
            ? prev.meetings.map((item) => (item.id === id ? { ...item, ...baseRow } : item))
            : [
                {
                  id: `meet-${Date.now()}`,
                  ...baseRow,
                  origin: studio ? "studio" : "client",
                  author: userName,
                  status: status || (studio ? "confirmed" : "requested"),
                  created_at: new Date().toISOString(),
                },
                ...prev.meetings,
              ],
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = id
        ? await supabase.from("portal_meetings").update(baseRow).eq("id", id)
        : await supabase.from("portal_meetings").insert(row);
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, studio, userName, mutateDemo, fetchLiveDataset],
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
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          meetings: prev.meetings.map((m) => (m.id === meetingId ? { ...m, ...patch } : m)),
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = await supabase
        .from("portal_meetings")
        .update(patch)
        .eq("id", meetingId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const removeMeeting = useCallback(
    async (meetingId: string): Promise<void> => {
      if (!data) return;
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          meetings: prev.meetings.filter((m) => m.id !== meetingId),
        }));
        await hapticTap();
        return;
      }
      const { error: err } = await supabase.from("portal_meetings").delete().eq("id", meetingId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, mutateDemo, fetchLiveDataset],
  );

  const saveRating = useCallback(
    async ({ score, comment }: { score: number; comment?: string }): Promise<void> => {
      if (!data) return;
      const month = `${todayIso().slice(0, 7)}-01`;
      const row: PortalRating = {
        client_id: data.client.id,
        month,
        user_id: user?.id || "demo-user",
        author: userName,
        score,
        comment: comment?.trim() || null,
        created_at: new Date().toISOString(),
      };
      if (mode !== "live") {
        mutateDemo((prev) => ({
          ...prev,
          ratings: [row, ...prev.ratings.filter((r) => r.month !== month)],
        }));
        await hapticSuccess();
        return;
      }
      const { error: err } = await supabase
        .from("portal_ratings")
        .upsert(row, { onConflict: "client_id,month,user_id" });
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, user?.id, userName, mutateDemo, fetchLiveDataset],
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
      if (!target) return;
      await hapticTap();
      await WebBrowser.openBrowserAsync(target);
    },
    [mode],
  );

  const chatUserId = user?.id ?? null;

  const value = useMemo<PortalContextValue>(
    () => ({
      booting,
      mode,
      authenticated,
      studio,
      userEmail,
      userName,
      portals,
      activeEntry,
      data,
      loadingData,
      refreshing,
      offline,
      error,
      themePref,
      biometricAvailable,
      biometricEnabled,
      locked,
      overlay,
      unreadCount,
      homeWidgets,
      homeShortcuts,
      dockShowLabels,
      setHomeWidgets,
      setHomeShortcuts,
      setDockShowLabels,
      resetHomeConfig,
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
    }),
    [
      booting,
      mode,
      authenticated,
      studio,
      userEmail,
      userName,
      portals,
      activeEntry,
      data,
      loadingData,
      refreshing,
      offline,
      error,
      themePref,
      biometricAvailable,
      biometricEnabled,
      locked,
      overlay,
      unreadCount,
      homeWidgets,
      homeShortcuts,
      dockShowLabels,
      setHomeWidgets,
      setHomeShortcuts,
      setDockShowLabels,
      resetHomeConfig,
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
    ],
  );

  return <PortalContext.Provider value={value}>{children}</PortalContext.Provider>;
}

export function usePortal(): PortalContextValue {
  const ctx = useContext(PortalContext);
  if (!ctx) {
    throw new Error("usePortal must be used inside PortalProvider");
  }
  return ctx;
}
