// Archivos del bucket privado del portal (logos, portadas): la base guarda la ruta
// y se muestran con una URL firmada, como hace el panel (createSignedUrl, 1 h).

import { useEffect, useState } from "react";

import { supabase } from "./supabase";

const BUCKET = "portal";
const TTL_S = 3600;
/** Se renueva un poco antes de que caduque. */
const MARGIN_MS = 5 * 60 * 1000;

const cache = new Map<string, { url: string; until: number }>();
const pending = new Map<string, Promise<string | null>>();

const isAbsolute = (v: string): boolean => /^(https?:|data:|file:)/i.test(v);

function cached(path: string): string | null {
  const hit = cache.get(path);
  return hit && hit.until > Date.now() ? hit.url : null;
}

/** URL lista para <Image> de una ruta del bucket (o la misma si ya es absoluta). */
export async function signedUrl(path?: string | null): Promise<string | null> {
  const p = String(path || "").trim();
  if (!p) return null;
  if (isAbsolute(p)) return p;
  const hit = cached(p);
  if (hit) return hit;
  const running = pending.get(p);
  if (running) return running;
  const job = (async () => {
    try {
      const { data, error } = await supabase.storage.from(BUCKET).createSignedUrl(p, TTL_S);
      if (error || !data?.signedUrl) return null;
      cache.set(p, { url: data.signedUrl, until: Date.now() + TTL_S * 1000 - MARGIN_MS });
      return data.signedUrl;
    } catch {
      return null;
    } finally {
      pending.delete(p);
    }
  })();
  pending.set(p, job);
  return job;
}

/** Hook: la URL firmada de una ruta del bucket; null mientras llega o si no hay. */
export function useStorageUrl(path?: string | null): string | null {
  const p = String(path || "").trim();
  const now = !p ? null : isAbsolute(p) ? p : cached(p);
  const [state, setState] = useState<{ path: string; url: string | null }>({ path: p, url: now });

  useEffect(() => {
    if (!p || isAbsolute(p) || cached(p)) return;
    let alive = true;
    void signedUrl(p).then((url) => {
      if (alive) setState({ path: p, url });
    });
    return () => {
      alive = false;
    };
  }, [p]);

  if (now) return now;
  return state.path === p ? state.url : null;
}
