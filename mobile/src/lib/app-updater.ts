import AsyncStorage from "@react-native-async-storage/async-storage";
import Constants from "expo-constants";
import { NativeEventEmitter, NativeModules, Platform } from "react-native";

import { NEGOCIO_ORIGIN } from "./negocio-config";
import { openSafeHttpUrl } from "./safe-url";

export const UPDATE_MANIFEST_URL = `${NEGOCIO_ORIGIN}/api/portal-app/version`;
const DISMISS_KEY = "schwarck_portal_update_dismissed_v1";
const DISMISS_MS = 24 * 60 * 60 * 1000;
const CHECK_TIMEOUT_MS = 10_000;

export interface AppBuildInfo {
  versionName: string;
  versionCode: number;
  distChannel: "direct" | "play" | "other";
  selfUpdateEnabled: boolean;
  packageName: string;
}

export interface RemoteRelease {
  versionCode: number;
  versionName: string;
  minVersionCode: number;
  required: boolean;
  apkUrl: string;
  sha256: string;
  sizeBytes: number;
  playUrl: string;
  notes: string[];
  releasedAt: string;
}

export interface DownloadProgress {
  received: number;
  total: number;
  /** 0..1 cuando el servidor envía Content-Length; -1 si es indeterminado. */
  progress: number;
  stage: "downloading" | "verifying";
}

export type UpdateStatus =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "needs_permission"
  | "installing"
  | "error";

export interface UpdateState {
  status: UpdateStatus;
  visible: boolean;
  info: AppBuildInfo | null;
  release: RemoteRelease | null;
  mandatory: boolean;
  progress: DownloadProgress | null;
  error: string | null;
  /** true cuando el usuario tocó «Buscar actualizaciones» manualmente. */
  manual: boolean;
}

interface NativeAppUpdater {
  getAppInfo(): Promise<AppBuildInfo>;
  canRequestPackageInstalls(): Promise<boolean>;
  openInstallPermissionSettings(): Promise<boolean>;
  downloadAndInstall(
    url: string,
    sha256: string | null,
  ): Promise<{ status: "needs_permission" | "installing"; sha256?: string; size?: number }>;
  installDownloaded(): Promise<{ status: "needs_permission" | "installing" }>;
  cancelDownload(): void;
  clearCache(): void;
  addListener(eventName: string): void;
  removeListeners(count: number): void;
}

const nativeUpdater: NativeAppUpdater | null =
  Platform.OS === "android" && NativeModules.AppUpdater
    ? (NativeModules.AppUpdater as NativeAppUpdater)
    : null;

const emitter = nativeUpdater ? new NativeEventEmitter(NativeModules.AppUpdater) : null;

let cachedInfo: AppBuildInfo | null = null;
let autoChecked = false;
let state: UpdateState = {
  status: "idle",
  visible: false,
  info: null,
  release: null,
  mandatory: false,
  progress: null,
  error: null,
  manual: false,
};

type Listener = (next: UpdateState) => void;
const listeners = new Set<Listener>();

function setState(patch: Partial<UpdateState>): void {
  state = { ...state, ...patch };
  for (const fn of listeners) fn(state);
}

export function getUpdateState(): UpdateState {
  return state;
}

export function subscribeUpdate(listener: Listener): () => void {
  listeners.add(listener);
  listener(state);
  return () => {
    listeners.delete(listener);
  };
}

export function formatBytesMb(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "";
  const mb = bytes / (1024 * 1024);
  return mb >= 10 ? `${mb.toFixed(1)} MB` : `${mb.toFixed(2)} MB`;
}

function fallbackAppInfo(): AppBuildInfo {
  const versionName = Constants.expoConfig?.version || "1.1.0";
  const versionCode = Number(Constants.expoConfig?.android?.versionCode) || 2;
  return {
    versionName,
    versionCode,
    distChannel: "other",
    selfUpdateEnabled: false,
    packageName: Constants.expoConfig?.android?.package || "com.schwarckdev.portal",
  };
}

export async function getAppBuildInfo(): Promise<AppBuildInfo> {
  if (cachedInfo) return cachedInfo;
  if (nativeUpdater) {
    try {
      const raw = await nativeUpdater.getAppInfo();
      cachedInfo = {
        versionName: String(raw.versionName || "1.1.0"),
        versionCode: Number(raw.versionCode) || 1,
        distChannel: raw.distChannel === "play" ? "play" : raw.distChannel === "direct" ? "direct" : "other",
        selfUpdateEnabled: Boolean(raw.selfUpdateEnabled),
        packageName: String(raw.packageName || "com.schwarckdev.portal"),
      };
      return cachedInfo;
    } catch {
      // Fall back to Expo config if native lookup fails.
    }
  }
  cachedInfo = fallbackAppInfo();
  return cachedInfo;
}

function parseRelease(raw: unknown): RemoteRelease | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  const versionCode = Number(r.versionCode);
  const versionName = String(r.versionName ?? "").trim();
  if (!Number.isFinite(versionCode) || versionCode < 1 || !versionName) return null;
  const apkUrl = String(r.apkUrl ?? "").trim();
  const playUrl = String(r.playUrl ?? "").trim();
  const notes = Array.isArray(r.notes)
    ? r.notes.map((x) => String(x ?? "").trim()).filter(Boolean).slice(0, 20)
    : [];
  return {
    versionCode: Math.floor(versionCode),
    versionName,
    minVersionCode: Math.max(0, Math.floor(Number(r.minVersionCode) || 0)),
    required: Boolean(r.required),
    apkUrl: apkUrl.startsWith("https://") ? apkUrl : "",
    sha256: String(r.sha256 ?? "").trim().toLowerCase(),
    sizeBytes: Math.max(0, Math.floor(Number(r.sizeBytes) || 0)),
    playUrl: playUrl.startsWith("https://") ? playUrl : "",
    notes,
    releasedAt: String(r.releasedAt ?? "").trim(),
  };
}

async function isDismissed(versionCode: number): Promise<boolean> {
  try {
    const raw = await AsyncStorage.getItem(DISMISS_KEY);
    if (!raw) return false;
    const parsed = JSON.parse(raw) as { versionCode?: number; at?: number };
    return (
      parsed.versionCode === versionCode &&
      typeof parsed.at === "number" &&
      Date.now() - parsed.at < DISMISS_MS
    );
  } catch {
    return false;
  }
}

export async function dismissUpdate(): Promise<void> {
  if (state.mandatory) return;
  const code = state.release?.versionCode;
  setState({ visible: false });
  if (code) {
    try {
      await AsyncStorage.setItem(DISMISS_KEY, JSON.stringify({ versionCode: code, at: Date.now() }));
    } catch {
      // ignore storage failures
    }
  }
}

export type CheckOutcome =
  | { kind: "available"; release: RemoteRelease; info: AppBuildInfo }
  | { kind: "up_to_date"; info: AppBuildInfo }
  | { kind: "unsupported"; info: AppBuildInfo }
  | { kind: "error"; message: string; info: AppBuildInfo };

export async function checkForUpdate(opts?: {
  force?: boolean;
  manual?: boolean;
}): Promise<CheckOutcome> {
  const manual = Boolean(opts?.manual);
  const force = Boolean(opts?.force || manual);
  const info = await getAppBuildInfo();

  if (Platform.OS !== "android") {
    return { kind: "unsupported", info };
  }
  if (!force && autoChecked) {
    return state.release ? { kind: "available", release: state.release, info } : { kind: "up_to_date", info };
  }
  autoChecked = true;

  if (state.status === "downloading" || state.status === "installing") {
    if (manual && state.release) {
      setState({ visible: true, manual: true });
      return { kind: "available", release: state.release, info };
    }
    return { kind: "up_to_date", info };
  }

  setState({ status: "checking", info, manual, error: null });

  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), CHECK_TIMEOUT_MS);
  try {
    const res = await fetch(`${UPDATE_MANIFEST_URL}?t=${Date.now()}`, {
      method: "GET",
      headers: { Accept: "application/json", "Cache-Control": "no-cache" },
      cache: "no-store",
      signal: controller.signal,
    });
    if (!res.ok) {
      throw new Error(`El servidor respondió ${res.status}.`);
    }
    const release = parseRelease(await res.json());
    if (!release || release.versionCode <= info.versionCode) {
      // Limpia cualquier APK sobrante de una actualización anterior.
      nativeUpdater?.clearCache();
      setState({ status: "idle", visible: false, release: null, mandatory: false, progress: null, error: null });
      return { kind: "up_to_date", info };
    }

    // En la edición Play Store nunca descargamos APK: solo redirigimos a la ficha si existe playUrl.
    const canOffer = info.selfUpdateEnabled ? Boolean(release.apkUrl) : Boolean(release.playUrl);
    if (!canOffer) {
      setState({ status: "idle", visible: false, release: null, mandatory: false });
      return { kind: "up_to_date", info };
    }

    const mandatory = release.required || (release.minVersionCode > 0 && info.versionCode < release.minVersionCode);
    if (!force && !mandatory && (await isDismissed(release.versionCode))) {
      setState({ status: "idle", visible: false, release, mandatory: false });
      return { kind: "available", release, info };
    }

    setState({
      status: "available",
      visible: true,
      info,
      release,
      mandatory,
      progress: null,
      error: null,
      manual,
    });
    return { kind: "available", release, info };
  } catch (err) {
    const message =
      err instanceof Error && err.name === "AbortError"
        ? "Tiempo de espera agotado al comprobar actualizaciones."
        : err instanceof Error
          ? err.message
          : "No se pudo comprobar si hay una versión nueva.";
    setState({ status: "idle", error: manual ? message : null });
    return { kind: "error", message, info };
  } finally {
    clearTimeout(timer);
  }
}

export async function startUpdate(): Promise<void> {
  const { info, release } = state;
  if (!info || !release) return;

  if (!info.selfUpdateEnabled || !nativeUpdater) {
    const target = info.selfUpdateEnabled ? release.apkUrl : release.playUrl;
    if (target) {
      await openSafeHttpUrl(target, { inApp: false });
    }
    return;
  }

  if (!release.apkUrl) {
    setState({ status: "error", error: "No hay un enlace de descarga configurado para esta versión." });
    return;
  }

  setState({
    status: "downloading",
    error: null,
    progress: { received: 0, total: release.sizeBytes || -1, progress: -1, stage: "downloading" },
  });

  const sub = emitter?.addListener("AppUpdaterProgress", (raw: unknown) => {
    const ev = (raw && typeof raw === "object" ? raw : {}) as Partial<DownloadProgress>;
    setState({
      progress: {
        received: Number(ev.received) || 0,
        total: Number(ev.total) || release.sizeBytes || -1,
        progress: typeof ev.progress === "number" ? ev.progress : -1,
        stage: ev.stage === "verifying" ? "verifying" : "downloading",
      },
    });
  });

  try {
    const res = await nativeUpdater.downloadAndInstall(
      release.apkUrl,
      release.sha256 || null,
    );
    if (res.status === "needs_permission") {
      setState({ status: "needs_permission", progress: null, error: null });
    } else {
      setState({ status: "installing", progress: null, error: null });
    }
  } catch (err) {
    const code = (err as { code?: string } | null)?.code;
    if (code === "CANCELLED") {
      setState({ status: "available", progress: null, error: null });
      return;
    }
    const msg = err instanceof Error ? err.message : "No se pudo descargar la actualización.";
    setState({ status: "error", progress: null, error: msg });
  } finally {
    sub?.remove();
  }
}

export function cancelUpdateDownload(): void {
  if (state.status !== "downloading") return;
  nativeUpdater?.cancelDownload();
  setState({ status: "available", progress: null, error: null });
}

export async function openInstallPermission(): Promise<void> {
  if (!nativeUpdater) return;
  try {
    await nativeUpdater.openInstallPermissionSettings();
  } catch (err) {
    const msg = err instanceof Error ? err.message : "No se pudieron abrir los ajustes de Android.";
    setState({ status: "error", error: msg });
  }
}

export async function retryInstallDownloaded(): Promise<void> {
  if (!nativeUpdater) return;
  try {
    const allowed = await nativeUpdater.canRequestPackageInstalls();
    if (!allowed) {
      setState({ status: "needs_permission", error: null });
      return;
    }
    const res = await nativeUpdater.installDownloaded();
    if (res.status === "needs_permission") {
      setState({ status: "needs_permission", error: null });
    } else {
      setState({ status: "installing", error: null });
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : "No se pudo abrir el instalador.";
    setState({ status: "error", error: msg });
  }
}

export async function openApkInBrowser(): Promise<void> {
  const url = state.info?.selfUpdateEnabled ? state.release?.apkUrl : state.release?.playUrl;
  if (url) {
    await openSafeHttpUrl(url, { inApp: false });
  }
}
