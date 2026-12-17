// Avisos en el teléfono.
//
// Llegan por dos caminos. Al instante: el servidor manda un mensaje silencioso por Firebase,
// Android despierta la app y ella lo enseña (push.ts). Y de respaldo: cada cierto tiempo
// (Android decide cuándo, como muy seguido cada 15 minutos) la app mira en Supabase si hay
// algo nuevo. Lo que llegó por el primero no se repite por el segundo. Además deja
// programados, sin depender de Internet, el resumen de la mañana y cada reunión.
//
// Respeta el horario de No molestar y las categorías apagadas. Lo que ya se avisó se
// recuerda en el teléfono para no repetirlo.

import AsyncStorage from "@react-native-async-storage/async-storage";
import * as BackgroundTask from "expo-background-task";
import * as Notifications from "expo-notifications";
import { AndroidImportance } from "expo-notifications";
import * as TaskManager from "expo-task-manager";
import { AppState, Linking, Platform } from "react-native";

import { daySummaries } from "./agenda-negocio";
import { todayIso } from "./format";
import type { NgData } from "./negocio-types";
import { DND_STORAGE_KEY, buildUnifiedNotifications, fetchCrossPortalSnapshot, getDndStatus, normalizeDnd } from "./notifications";
import type { NotificationCategory, NotificationTarget, UnifiedNotification } from "./notifications";
import { memberCan } from "./portal-perms";
import { forgetPhone, pausePhone, registerPhone, testPhone } from "./push";
import { parsePush, pushRef, pushTarget, samePush } from "./push-mensaje";
import type { PushAviso } from "./push-mensaje";
import { supabase } from "./supabase";
import type { PortalDataset, PortalEntry, PortalMeeting } from "./types";

const TASK = "schwarck-avisos";
const PUSH_TASK = "schwarck-aviso-al-instante";
const SEEN_KEY = "schwarck:mobile:avisos-vistos:v1";
const PREFS_KEY = "schwarck:mobile:avisos:v1";
const CHAT_READ = "schwarck:mobile:chat-read:";
const MAX_SEEN = 600;
/** Más de estos a la vez se juntan en uno. */
const MAX_AT_ONCE = 4;

export interface AvisosPrefs {
  /** Avisar en este teléfono. */
  on: boolean;
  /** Resumen de lo del día, y a qué hora (HH:MM). Solo en el estudio. */
  morning: boolean;
  morningAt: string;
  /** Minutos antes de una reunión (0: sin recordatorio). */
  meeting: number;
}
export const DEFAULT_AVISOS: AvisosPrefs = { on: true, morning: true, morningAt: "08:30", meeting: 60 };

export async function readAvisosPrefs(): Promise<AvisosPrefs> {
  try {
    return { ...DEFAULT_AVISOS, ...(JSON.parse((await AsyncStorage.getItem(PREFS_KEY)) || "{}") as Partial<AvisosPrefs>) };
  } catch {
    return DEFAULT_AVISOS;
  }
}
export const saveAvisosPrefs = (prefs: AvisosPrefs): Promise<void> => AsyncStorage.setItem(PREFS_KEY, JSON.stringify(prefs));

// ── Permiso ──

/** on: puede avisar. ask: aún no se ha preguntado. blocked: hay que activarlo en los ajustes del teléfono. */
export type AvisosPermission = "on" | "ask" | "blocked";
const toPermission = (p: Notifications.NotificationPermissionsStatus): AvisosPermission => (p.granted ? "on" : p.canAskAgain ? "ask" : "blocked");

export async function avisosPermission(): Promise<AvisosPermission> {
  if (Platform.OS === "web") return "blocked";
  return toPermission(await Notifications.getPermissionsAsync());
}
/** Pregunta con la ventana del sistema. Si ya se negó, abre los ajustes de la app. */
export async function askAvisos(): Promise<AvisosPermission> {
  const now = await avisosPermission();
  if (now === "blocked") {
    await Linking.openSettings();
    return now;
  }
  await ensureChannels();
  return now === "on" ? now : toPermission(await Notifications.requestPermissionsAsync());
}

async function ensureChannels(): Promise<void> {
  if (Platform.OS !== "android") return;
  const { HIGH, DEFAULT } = AndroidImportance;
  await Promise.all([
    Notifications.setNotificationChannelAsync("importante", { name: "Importante", description: "Firmas, cambios pedidos, vencimientos y reuniones", importance: HIGH, vibrationPattern: [0, 180, 90, 180], lightColor: "#00b8d4" }),
    Notifications.setNotificationChannelAsync("general", { name: "General", description: "Mensajes, entregas y novedades", importance: DEFAULT, lightColor: "#00b8d4" }),
    Notifications.setNotificationChannelAsync("resumen", { name: "Resumen de la mañana", description: "Lo que hay para el día", importance: DEFAULT }),
  ]);
}

// ── Qué hay de nuevo ──

/** La categoría del perfil del cliente a la que pertenece cada aviso (para poder apagarla). */
const MUTE_OF: Record<NotificationCategory, string> = {
  task: "peticiones",
  submission: "peticiones",
  approval: "marketing",
  post: "avisos",
  signature: "avisos",
  overdue: "avisos",
  meeting: "avisos",
  lead: "avisos",
  message: "mensajes",
};

/** El aviso vuelve a salir si la cosa cambia (otra nota, otra fecha), no si solo pasa el tiempo. */
const keyOf = (n: UnifiedNotification, nowIso: string): string => (n.at === nowIso ? n.id : `${n.id}@${n.at}`);

async function studioNews(nowMs: number): Promise<UnifiedNotification[]> {
  const { data, error } = await supabase.from("portal_clients").select("*").eq("archived", false);
  if (error) throw new Error(error.message);
  const portals = (data ?? []).map((client) => ({ client, member: { user_id: "", name: "Schwarck", email: "", studio: true } })) as PortalEntry[];
  const crossPortal = await fetchCrossPortalSnapshot(portals.map((p) => p.client.id));
  return buildUnifiedNotifications({ studio: true, data: null, activeEntry: null, portals, crossPortal, ngData: null, can: () => true, chatRead: {}, nowMs });
}

async function clientNews(userId: string, nowMs: number): Promise<UnifiedNotification[]> {
  const { data: rows, error } = await supabase.from("portal_members").select("*, portal_clients(*)").eq("user_id", userId);
  if (error) throw new Error(error.message);
  const since = new Date(nowMs - 14 * 86_400_000).toISOString();
  const out: UnifiedNotification[] = [];
  for (const { portal_clients: client, ...member } of rows ?? []) {
    if (!client || client.archived) continue;
    const id = client.id as string;
    const of = (table: string) => supabase.from(`portal_${table}`).select("*").eq("client_id", id);
    const [tasks, content, documents, meetings, comments, posts, read] = await Promise.all([
      of("tasks").eq("status", "pending").limit(60),
      of("content").eq("status", "review").limit(60),
      of("documents").in("status", ["open", "partial", "viewed", "overdue", "sent"]).limit(40),
      of("meetings").eq("status", "confirmed").gte("starts_at", new Date(nowMs).toISOString()).limit(20),
      of("comments").eq("from_studio", true).gte("created_at", since).limit(80),
      of("posts").gte("occurred_at", since).order("occurred_at", { ascending: false }).limit(12),
      AsyncStorage.getItem(CHAT_READ + id),
    ]);
    const entry = { client, member } as PortalEntry;
    const muted = ((member.prefs as { mute?: string[] } | null)?.mute ?? []) as string[];
    const dataset = {
      client,
      members: [],
      submissions: [],
      tasks: tasks.data ?? [],
      content: content.data ?? [],
      documents: documents.data ?? [],
      meetings: meetings.data ?? [],
      comments: comments.data ?? [],
      posts: posts.data ?? [],
    } as unknown as PortalDataset;
    let chatRead: Record<string, string> = {};
    try {
      chatRead = JSON.parse(read || "{}") as Record<string, string>;
    } catch {
      // Sin el registro de lectura se avisa de más, no de menos.
    }
    const items = buildUnifiedNotifications({ studio: false, data: dataset, activeEntry: entry, portals: [entry], can: (perm) => memberCan(entry.member, entry.client, perm, false), chatRead, nowMs });
    out.push(...items.filter((n) => !muted.includes(MUTE_OF[n.category])));
  }
  return out;
}

async function show(title: string, body: string, data: Record<string, unknown>, urgent: boolean, tag?: string): Promise<void> {
  await Notifications.scheduleNotificationAsync({
    // Con la misma marca, el nuevo sustituye al anterior en vez de amontonarse.
    ...(tag ? { identifier: tag } : {}),
    content: { title, body, data, sound: "default", color: "#00b8d4" },
    trigger: Platform.OS === "android" ? { channelId: urgent ? "importante" : "general" } : null,
  });
}

// ── Al instante ──

/** De qué hablan los avisos que acaban de llegar al momento, y cuándo: la revisión no los repite. */
const pushed = new Map<string, number>();
const PUSH_FRESH_MS = 10 * 60_000;
let chatOnScreen: string | null = null;
/** La conversación que se está leyendo («destino:id»): de esa no hace falta avisar. */
export function setChatOnScreen(key: string | null): void {
  chatOnScreen = key;
}

async function showPush(aviso: PushAviso): Promise<void> {
  const [prefs, permission, session, rawDnd] = await Promise.all([readAvisosPrefs(), avisosPermission(), supabase.auth.getSession(), AsyncStorage.getItem(DND_STORAGE_KEY)]);
  if (!prefs.on || permission !== "on" || session.data.session?.user.id !== aviso.user) return;
  const dnd = normalizeDnd(JSON.parse(rawDnd || "null"));
  if (getDndStatus(dnd).active && !(dnd.allowUrgent && aviso.urgent)) return;

  const target = pushTarget(aviso);
  const ref = pushRef(aviso.tag);
  if (ref) pushed.set(ref, Date.now());
  const reading = AppState.currentState === "active" && target?.kind === "portal-chat" && chatOnScreen === `${target.target}:${target.targetId}`;
  if (!reading) {
    await ensureChannels();
    await show(aviso.title, aviso.body, target ? { target } : { open: "avisos" }, aviso.urgent, aviso.tag || undefined);
  }
  // Se apunta como visto (y, de paso, se avisa de lo demás que hubiera). Si ya había una revisión
  // en marcha, empezó antes de este aviso: se espera y se hace otra.
  await running?.catch(() => 0);
  await checkAvisos({ quiet: AppState.currentState === "active" });
}

let running: Promise<number> | null = null;
/** Mira si hay algo nuevo y lo avisa. `quiet`: solo lo apunta como visto (la app está abierta). */
export function checkAvisos({ quiet = false }: { quiet?: boolean } = {}): Promise<number> {
  running ??= runCheck(quiet).finally(() => {
    running = null;
  });
  return running;
}

async function runCheck(quiet: boolean): Promise<number> {
  const [prefs, permission, session] = await Promise.all([readAvisosPrefs(), avisosPermission(), supabase.auth.getSession()]);
  const user = session.data.session?.user;
  if (!user || !prefs.on || permission !== "on") return 0;

  const nowMs = Date.now();
  const nowIso = new Date(nowMs).toISOString();
  const studio = user.app_metadata?.role === "admin";
  const news = studio ? await studioNews(nowMs) : await clientNews(user.id, nowMs);

  const raw = await AsyncStorage.getItem(SEEN_KEY);
  const saved = raw ? (JSON.parse(raw) as { user: string; ids: string[] }) : null;
  // La primera vez (o con otra cuenta) lo que ya estaba no es nuevo.
  const known = saved?.user === user.id ? new Set(saved.ids) : null;
  const fresh = news.filter((n) => !known?.has(keyOf(n, nowIso)));

  const dnd = normalizeDnd(JSON.parse((await AsyncStorage.getItem(DND_STORAGE_KEY)) || "null"));
  const silent = getDndStatus(dnd, new Date(nowMs)).active;
  // Lo que se calla por No molestar no se da por visto: sale al acabar el silencio.
  const held = new Set(silent && !quiet && known ? fresh.filter((n) => !(dnd.allowUrgent && n.urgency === "urgent")).map((n) => n.id) : []);
  const arrived = (n: UnifiedNotification) => [...pushed].some(([ref, at]) => nowMs - at < PUSH_FRESH_MS && samePush(ref, n));
  const now = known && !quiet ? fresh.filter((n) => !held.has(n.id) && !arrived(n)) : [];

  if (now.length > MAX_AT_ONCE) {
    await show(`${now.length} novedades`, now.slice(0, 4).map((n) => `${n.eyebrow}: ${n.title}`).join("\n"), { open: "avisos" }, now.some((n) => n.urgency === "urgent"));
  } else {
    for (const n of now) {
      await show(studio && n.portalName ? `${n.portalName} · ${n.eyebrow}` : n.eyebrow, [n.title, n.body].filter(Boolean).join("\n").slice(0, 400), { target: n.target }, n.urgency === "urgent");
    }
  }
  const ids = [...(known ?? []), ...fresh.filter((n) => !held.has(n.id)).map((n) => keyOf(n, nowIso))].slice(-MAX_SEEN);
  await AsyncStorage.setItem(SEEN_KEY, JSON.stringify({ user: user.id, ids }));
  return now.length;
}

// ── Programados: el resumen de la mañana y las reuniones ──

async function replaceScheduled(prefix: string, next: { id: string; title: string; body: string; at: Date; channelId: string; data: Record<string, unknown> }[]): Promise<void> {
  const all = await Notifications.getAllScheduledNotificationsAsync();
  await Promise.all(all.filter((n) => n.identifier.startsWith(prefix)).map((n) => Notifications.cancelScheduledNotificationAsync(n.identifier)));
  for (const n of next) {
    await Notifications.scheduleNotificationAsync({
      identifier: `${prefix}${n.id}`,
      content: { title: n.title, body: n.body, data: n.data, sound: "default", color: "#00b8d4" },
      trigger: { type: Notifications.SchedulableTriggerInputTypes.DATE, date: n.at, channelId: n.channelId },
    });
  }
}

/** Deja puestos los resúmenes de los próximos siete días, con lo que hay ahora en Negocio. */
export async function scheduleMornings(data: NgData | null): Promise<void> {
  const prefs = await readAvisosPrefs();
  if (!data || !prefs.on || !prefs.morning || (await avisosPermission()) !== "on") {
    await replaceScheduled("manana-", []);
    return;
  }
  const [h, m] = prefs.morningAt.split(":").map(Number);
  const list = daySummaries(data).flatMap((s) => {
    const at = new Date(`${s.day}T00:00:00`);
    at.setHours(h || 8, m || 0, 0, 0);
    return at.getTime() > Date.now() ? [{ id: s.day, title: s.title, body: s.lines.join("\n"), at, channelId: "resumen", data: { open: "calendario" } }] : [];
  });
  await replaceScheduled("manana-", list);
}

/** Un recordatorio antes de cada reunión confirmada del portal abierto. */
export async function scheduleMeetings(meetings: PortalMeeting[], clientId: string): Promise<void> {
  const prefs = await readAvisosPrefs();
  const list =
    !prefs.on || !prefs.meeting || (await avisosPermission()) !== "on"
      ? []
      : meetings.flatMap((m) => {
          const start = m.status === "confirmed" && m.starts_at ? Date.parse(m.starts_at) : NaN;
          const at = new Date(start - prefs.meeting * 60_000);
          if (!Number.isFinite(start) || at.getTime() <= Date.now()) return [];
          const hour = new Date(start).toLocaleTimeString("es-VE", { hour: "numeric", minute: "2-digit" });
          const target: NotificationTarget = { kind: "portal-meeting", clientId, id: m.id };
          return [{ id: m.id, title: `Reunión a las ${hour}`, body: m.topic || "Reunión", at, channelId: "importante", data: { target } }];
        });
  await replaceScheduled(`reunion-${clientId}-`, list);
}

// ── Arranque ──

// Se define al cargar la app: cuando Android la despierta, no hay ninguna pantalla.
if (Platform.OS !== "web" && !TaskManager.isTaskDefined(TASK)) {
  TaskManager.defineTask(TASK, async () => {
    try {
      await checkAvisos();
      return BackgroundTask.BackgroundTaskResult.Success;
    } catch {
      return BackgroundTask.BackgroundTaskResult.Failed;
    }
  });
  TaskManager.defineTask(PUSH_TASK, async ({ data }) => {
    const aviso = parsePush(data);
    if (aviso) await showPush(aviso).catch(() => {});
  });
  // Con la app abierta se ve, pero no suena.
  Notifications.setNotificationHandler({
    handleNotification: async () => ({ shouldShowBanner: true, shouldShowList: true, shouldPlaySound: false, shouldSetBadge: false }),
  });
}

/** Deja la vigilancia puesta o la quita, según el permiso y lo elegido. */
export async function syncAvisosTask(): Promise<void> {
  if (Platform.OS === "web") return;
  const [prefs, permission] = await Promise.all([readAvisosPrefs(), avisosPermission()]);
  const want = prefs.on && permission === "on";
  const [has, hasPush] = await Promise.all([TaskManager.isTaskRegisteredAsync(TASK), TaskManager.isTaskRegisteredAsync(PUSH_TASK)]);
  if (want) {
    await ensureChannels();
    if (!has) await BackgroundTask.registerTaskAsync(TASK, { minimumInterval: 15 });
    if (!hasPush) await Notifications.registerTaskAsync(PUSH_TASK);
    await registerPhone();
  } else {
    if (has) await BackgroundTask.unregisterTaskAsync(TASK);
    if (hasPush) await Notifications.unregisterTaskAsync(PUSH_TASK);
    await pausePhone().catch(() => {});
  }
}

/** Al cerrar sesión no debe quedar nada de esa cuenta. */
export async function clearAvisos(): Promise<void> {
  if (Platform.OS === "web") return;
  await Promise.all([Notifications.cancelAllScheduledNotificationsAsync(), Notifications.dismissAllNotificationsAsync(), AsyncStorage.removeItem(SEEN_KEY), forgetPhone()]).catch(() => {});
}

/**
 * Un aviso de prueba, para comprobar que suena y se ve. Si este teléfono está apuntado, da la
 * vuelta entera por el servidor y Firebase; si no, lo crea la app.
 */
export async function testAviso(live: boolean): Promise<void> {
  await ensureChannels();
  if (live && (await registerPhone(true)) && (await testPhone()) > 0) return;
  await show("Los avisos funcionan", `Así te llegarán las novedades. Prueba del ${todayIso().split("-").reverse().join("/")}.`, { open: "avisos" }, true);
}

export type AvisoTap = { target?: NotificationTarget; open?: "avisos" | "calendario" };
/** Lo que se tocó, también si ese toque fue el que abrió la app. Devuelve cómo dejar de escuchar. */
export function onAvisoTap(fn: (tap: AvisoTap) => void): () => void {
  if (Platform.OS === "web") return () => {};
  const handle = (r: Notifications.NotificationResponse | null) => {
    if (!r) return;
    Notifications.clearLastNotificationResponse();
    fn((r.notification.request.content.data ?? {}) as AvisoTap);
  };
  handle(Notifications.getLastNotificationResponse());
  const sub = Notifications.addNotificationResponseReceivedListener(handle);
  return () => sub.remove();
}
