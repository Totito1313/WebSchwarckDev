// El registro de este teléfono para los avisos al instante (Firebase Cloud Messaging).
//
// Firebase solo hace de timbre: despierta la app con un mensaje silencioso y el aviso lo enseña
// la app (avisos.ts). Si falta la configuración de Firebase, o el teléfono no tiene los servicios
// de Google, aquí no falla nada: queda la revisión que la app hace por su cuenta.

import AsyncStorage from "@react-native-async-storage/async-storage";
import Constants from "expo-constants";
import * as Notifications from "expo-notifications";
import { Platform } from "react-native";

import { FUNCTION_URL, SUPABASE_KEY, supabase } from "./supabase";

const KEY = "schwarck:mobile:telefono-avisos:v1";
/** Aunque nada cambie, se vuelve a apuntar cada semana: así se sabe que sigue vivo. */
const RENEW_MS = 7 * 86_400_000;

interface Saved {
  token: string;
  user: string;
  at: number;
  /** El servidor tiene Firebase puesto: los avisos llegan al momento. */
  live: boolean;
}

async function read(): Promise<Saved | null> {
  try {
    return JSON.parse((await AsyncStorage.getItem(KEY)) || "null") as Saved | null;
  } catch {
    return null;
  }
}

async function serverReady(): Promise<boolean> {
  const res = await fetch(`${FUNCTION_URL}?action=vapid`, { headers: { apikey: SUPABASE_KEY } });
  return res.ok && ((await res.json()) as { phones?: boolean }).phones === true;
}

/** Apunta este teléfono para la sesión abierta. Devuelve si los avisos llegarán al instante. */
export async function registerPhone(force = false): Promise<boolean> {
  if (Platform.OS !== "android") return false;
  const user = (await supabase.auth.getSession()).data.session?.user.id;
  if (!user) return false;
  try {
    const saved = await read();
    const token = String((await Notifications.getDevicePushTokenAsync()).data);
    if (!force && saved?.live && saved.token === token && saved.user === user && Date.now() - saved.at < RENEW_MS) return true;
    const { error } = await supabase.rpc("portal_device_on", { device_token: token, device_info: `Android ${Platform.Version} · ${Constants.expoConfig?.version ?? ""}` });
    if (error) return false;
    const live = await serverReady();
    await AsyncStorage.setItem(KEY, JSON.stringify({ token, user, at: Date.now(), live } satisfies Saved));
    return live;
  } catch {
    // Sin Firebase en esta compilación, sin servicios de Google o sin conexión.
    return false;
  }
}

/** Si en este teléfono los avisos llegan al momento, según el último registro. */
export const phoneIsLive = async (): Promise<boolean> => (await read())?.live === true;

/** Deja de avisar aquí, con la sesión aún abierta (al apagar los avisos). */
export async function pausePhone(): Promise<void> {
  const saved = await read();
  if (!saved) return;
  await AsyncStorage.removeItem(KEY);
  await supabase.rpc("portal_device_off", { device_token: saved.token });
}

/** Al cerrar sesión: el registro se anula en Firebase y lo que se mande a él ya no llega a nadie. */
export async function forgetPhone(): Promise<void> {
  if (!(await read())) return;
  await AsyncStorage.removeItem(KEY);
  await Notifications.unregisterForNotificationsAsync();
}

/** Pide al servidor un aviso de prueba. Devuelve a cuántos teléfonos de esta cuenta salió. */
export async function testPhone(): Promise<number> {
  const token = (await supabase.auth.getSession()).data.session?.access_token;
  if (!token) return 0;
  const res = await fetch(FUNCTION_URL, {
    method: "POST",
    headers: { "content-type": "application/json", apikey: SUPABASE_KEY, authorization: `Bearer ${token}` },
    body: JSON.stringify({ action: "test" }),
  });
  const data = (await res.json().catch(() => ({}))) as { phones?: number; error?: string };
  if (!res.ok) throw new Error(data.error || "No se pudo enviar la prueba");
  return data.phones ?? 0;
}
