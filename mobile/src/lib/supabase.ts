import { createClient } from "@supabase/supabase-js";
import * as SecureStore from "expo-secure-store";
import { Platform } from "react-native";

export const SUPABASE_URL = "https://zblcnysojrogwbflived.supabase.co";
export const SUPABASE_KEY = "sb_publishable_hxX91IjQd5CsKYN4rkf31w_QICMqcC0";
export const FUNCTION_URL = "https://zblcnysojrogwbflived.supabase.co/functions/v1/portal";
export const BUCKET = "portal";

// Android Keystore via expo-secure-store tiene un límite práctico de ~2048 bytes por clave.
// Dividimos los JWT/sesiones grandes en fragmentos seguros de 1800 caracteres para que
// nunca falle el guardado de sesión en Android ni en iOS.
const CHUNK_SIZE = 1800;

function safeKey(key: string): string {
  return key.replace(/[^a-zA-Z0-9._-]/g, "_");
}

const secureChunkedStorage = {
  async getItem(rawKey: string): Promise<string | null> {
    if (Platform.OS === "web") return null;
    const key = safeKey(rawKey);
    try {
      const countRaw = await SecureStore.getItemAsync(`${key}.__chunks`);
      if (!countRaw) {
        return await SecureStore.getItemAsync(key);
      }
      const count = Number(countRaw);
      if (!Number.isFinite(count) || count <= 0) return null;
      const parts: string[] = [];
      for (let i = 0; i < count; i++) {
        const part = await SecureStore.getItemAsync(`${key}.__c${i}`);
        if (part === null) return null;
        parts.push(part);
      }
      return parts.join("");
    } catch {
      return null;
    }
  },

  async setItem(rawKey: string, value: string): Promise<void> {
    if (Platform.OS === "web") return;
    const key = safeKey(rawKey);
    await this.removeItem(rawKey);
    if (value.length <= CHUNK_SIZE) {
      await SecureStore.setItemAsync(key, value);
      return;
    }
    const count = Math.ceil(value.length / CHUNK_SIZE);
    for (let i = 0; i < count; i++) {
      const chunk = value.slice(i * CHUNK_SIZE, (i + 1) * CHUNK_SIZE);
      await SecureStore.setItemAsync(`${key}.__c${i}`, chunk);
    }
    await SecureStore.setItemAsync(`${key}.__chunks`, String(count));
  },

  async removeItem(rawKey: string): Promise<void> {
    if (Platform.OS === "web") return;
    const key = safeKey(rawKey);
    try {
      const countRaw = await SecureStore.getItemAsync(`${key}.__chunks`);
      if (countRaw) {
        const count = Number(countRaw);
        for (let i = 0; i < count; i++) {
          await SecureStore.deleteItemAsync(`${key}.__c${i}`).catch(() => {});
        }
        await SecureStore.deleteItemAsync(`${key}.__chunks`).catch(() => {});
      }
      await SecureStore.deleteItemAsync(key).catch(() => {});
    } catch {
      // ignore cleanup failures
    }
  },
};

export const supabase = createClient(SUPABASE_URL, SUPABASE_KEY, {
  auth: {
    storage: secureChunkedStorage,
    autoRefreshToken: true,
    persistSession: true,
    detectSessionInUrl: false,
    storageKey: "schwarck_portal_auth",
  },
});

export function friendlyError(message = ""): string {
  if (/notify_at/i.test(message)) {
    return "El aviso programado aún no está activo en el servidor: elige avisar ahora o sin aviso.";
  }
  if (/invalid login credentials/i.test(message)) {
    return "Correo o contraseña incorrectos.";
  }
  if (/failed to fetch|networkerror|network request failed|load failed/i.test(message)) {
    return "Sin conexión con el servidor. Revisa tu internet.";
  }
  if (/row-level security|violates|permission denied/i.test(message)) {
    return "No tienes permiso para hacer esta acción.";
  }
  if (/duplicate key/i.test(message)) {
    return "Ese registro ya existe.";
  }
  return message || "Algo salió mal. Intenta de nuevo.";
}
