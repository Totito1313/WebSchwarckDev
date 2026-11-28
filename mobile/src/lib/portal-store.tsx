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
import { BUCKET, friendlyError, supabase } from "./supabase";
import type {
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
  addComment: (target: string, targetId: string, body: string) => Promise<void>;
  submitDelivery: (params: {
    taskId?: string | null;
    kind: "message" | "link";
    body?: string;
    url?: string;
  }) => Promise<void>;
  markTaskSubmitted: (taskId: string) => Promise<void>;
  markSubmissionSeen: (submissionId: string) => Promise<void>;
  openResourceUrl: (url?: string | null, storagePath?: string | null) => Promise<void>;
}

const PortalContext = createContext<PortalContextValue | null>(null);

async function hapticSuccess(): Promise<void> {
  try {
    await Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success);
  } catch {
    // ignore on simulators without haptics
  }
}

async function hapticTap(): Promise<void> {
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

  const demoStoreRef = useRef<Record<string, PortalDataset>>({});
  const realtimeTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const isDemo = mode !== "live";
  const studio =
    mode === "demo-studio" || (mode === "live" && user?.app_metadata?.role === "admin");
  const authenticated = isDemo || Boolean(user);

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

      // Stale-while-revalidate: hidratar inmediatamente desde caché local offline.
      try {
        const cachedRaw = await AsyncStorage.getItem(`${CACHE_PREFIX}${clientId}`);
        if (cachedRaw) {
          const cached = JSON.parse(cachedRaw) as PortalDataset;
          setData((prev) => prev ?? cached);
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

  // Arranque inicial: tema guardado, biometría disponible y sesión de Supabase.
  useEffect(() => {
    let mounted = true;

    async function bootstrap(): Promise<void> {
      try {
        const savedTheme = (await AsyncStorage.getItem(THEME_STORAGE_KEY)) as ThemePref | null;
        if (savedTheme && ["system", "light", "dark"].includes(savedTheme)) {
          if (mounted) setThemePrefState(savedTheme);
          Uniwind.setTheme(savedTheme);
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
      if (!nextUser) {
        setMode((current) => (current === "live" ? "live" : current));
      }
    });

    return () => {
      mounted = false;
      authSub.subscription.unsubscribe();
    };
  }, [fetchLivePortals, fetchLiveDataset]);

  // Suscripción en tiempo real a los cambios de Supabase cuando estamos en modo live.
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
  }, []);

  const selectPortal = useCallback(
    async (clientId: string): Promise<void> => {
      await hapticTap();
      setActiveClientId(clientId);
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
      }, 320);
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
      const nextStatus = verdict === "approved" ? "approved" : "review";

      if (mode !== "live") {
        const updated: PortalDataset = {
          ...data,
          content: data.content.map((c) =>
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
        };
        demoStoreRef.current[data.client.id] = updated;
        setData(updated);
        await hapticSuccess();
        return;
      }

      const patch: Record<string, unknown> = {
        client_verdict: verdict,
        client_verdict_at: nowIso,
        client_verdict_name: userName,
      };
      if (note?.trim()) patch.client_note = note.trim();
      if (verdict === "approved") patch.status = nextStatus;

      const { error: err } = await supabase
        .from("portal_content")
        .update(patch)
        .eq("id", contentId);
      if (err) throw new Error(friendlyError(err.message));
      await hapticSuccess();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, userName, fetchLiveDataset],
  );

  const addComment = useCallback(
    async (target: string, targetId: string, body: string): Promise<void> => {
      const clean = body.trim();
      if (!data || !clean) return;
      const nowIso = new Date().toISOString();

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
        };
        const updated: PortalDataset = {
          ...data,
          comments: [...data.comments, comment],
        };
        demoStoreRef.current[data.client.id] = updated;
        setData(updated);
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
      });
      if (err) throw new Error(friendlyError(err.message));
      await hapticTap();
      await fetchLiveDataset(data.client.id, false);
    },
    [data, mode, studio, userName, fetchLiveDataset],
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
        const updated: PortalDataset = {
          ...data,
          submissions: [sub, ...data.submissions],
          tasks: taskId
            ? data.tasks.map((t) =>
                t.id === taskId ? { ...t, status: "submitted", submitted_at: nowIso } : t,
              )
            : data.tasks,
        };
        demoStoreRef.current[data.client.id] = updated;
        setData(updated);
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
    [data, mode, userName, fetchLiveDataset],
  );

  const markTaskSubmitted = useCallback(
    async (taskId: string): Promise<void> => {
      if (!data) return;
      const nowIso = new Date().toISOString();
      const nextStatus = studio ? "done" : "submitted";

      if (mode !== "live") {
        const updated: PortalDataset = {
          ...data,
          tasks: data.tasks.map((t) =>
            t.id === taskId
              ? {
                  ...t,
                  status: nextStatus,
                  submitted_at: nextStatus === "submitted" ? nowIso : t.submitted_at,
                  done_at: nextStatus === "done" ? nowIso : t.done_at,
                }
              : t,
          ),
        };
        demoStoreRef.current[data.client.id] = updated;
        setData(updated);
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
    [data, mode, studio, fetchLiveDataset],
  );

  const markSubmissionSeen = useCallback(
    async (submissionId: string): Promise<void> => {
      if (!data) return;
      const nowIso = new Date().toISOString();
      if (mode !== "live") {
        const updated: PortalDataset = {
          ...data,
          submissions: data.submissions.map((s) =>
            s.id === submissionId ? { ...s, seen_at: nowIso } : s,
          ),
        };
        demoStoreRef.current[data.client.id] = updated;
        setData(updated);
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
    [data, mode, fetchLiveDataset],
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
      submitDelivery,
      markTaskSubmitted,
      markSubmissionSeen,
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
      submitDelivery,
      markTaskSubmitted,
      markSubmissionSeen,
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
