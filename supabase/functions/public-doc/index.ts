// Edge Function `public-doc` — Ventanilla pública para /documento/#token sobre Supabase.
// Reemplaza /api/public/doc/* de Cloudflare Worker KV sin romper ningún enlace existente.
//
// Contrato POST JSON:
//   { token, action?: '' | 'accept' | 'decline', password?, own?, name?, mode?, image?, reason? }
//   (`image`: la firma dibujada en PNG; `drawn` se sigue aceptando por compatibilidad.)
// Las imágenes de la hoja guardadas en Storage (`negocio/…` o `storage://negocio/…`) salen como
// enlaces firmados de una hora.

const SUPABASE_URL = Deno.env.get('SUPABASE_URL') ?? '';
const SERVICE_KEY = Deno.env.get('SUPABASE_SERVICE_ROLE_KEY') ?? '';
const NEGOCIO_BUCKET = 'negocio';

const SHARE_TOKEN = /^[A-Za-z0-9_-]{32}$/;
const SIGNABLE = new Set(['quote', 'proposal']);
const VIEW_GAP_MS = 30 * 60 * 1000;
const PUBLIC_FIELDS = [
  'type', 'number', 'status', 'issueDate', 'dueDate', 'supplyDate', 'validUntil', 'currency', 'equiv',
  'customer', 'from', 'items', 'discount', 'tax', 'withholding', 'shipping', 'payment',
  'notes', 'sections', 'sectionOrder', 'signature', 'style', 'title', 'blocks', 'method', 'balanceAfter',
  'invoiceNumber',
];

const ALLOWED_ORIGINS = new Set([
  'https://schwarckdev.com',
  'https://www.schwarckdev.com',
]);

const enc = new TextEncoder();
const pwAttempts = new Map<string, { count: number; until: number }>();

class Fail extends Error {
  status: number;
  extra?: Record<string, unknown>;
  constructor(status: number, message: string, extra?: Record<string, unknown>) {
    super(message);
    this.status = status;
    this.extra = extra;
  }
}

function corsHeaders(req: Request): HeadersInit {
  const origin = req.headers.get('origin') || '';
  const allow =
    ALLOWED_ORIGINS.has(origin) || /^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/i.test(origin)
      ? origin
      : 'https://schwarckdev.com';
  return {
    'access-control-allow-origin': allow,
    'access-control-allow-methods': 'POST, OPTIONS',
    'access-control-allow-headers': 'content-type, apikey',
    'vary': 'Origin',
    'cache-control': 'no-store',
  };
}

function jsonRes(req: Request, body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json; charset=utf-8', ...corsHeaders(req) },
  });
}

function hex(buf: ArrayBuffer): string {
  return [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

async function hashSharePassword(password: string, salt: string): Promise<string> {
  const key = await crypto.subtle.importKey('raw', enc.encode(password), 'PBKDF2', false, ['deriveBits']);
  const bits = await crypto.subtle.deriveBits(
    { name: 'PBKDF2', hash: 'SHA-256', salt: enc.encode(salt), iterations: 100_000 },
    key,
    256,
  );
  return hex(bits);
}

function constantTimeEqual(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
}

function checkRateLimit(key: string): boolean {
  const now = Date.now();
  const hit = pwAttempts.get(key);
  if (!hit || hit.until < now) {
    pwAttempts.set(key, { count: 1, until: now + 60_000 });
    return true;
  }
  hit.count += 1;
  if (pwAttempts.size > 1000) {
    for (const [k, v] of pwAttempts) if (v.until < now) pwAttempts.delete(k);
  }
  return hit.count <= 8;
}

async function rest<T = unknown>(path: string, init: RequestInit = {}): Promise<T> {
  const res = await fetch(`${SUPABASE_URL}/rest/v1/${path}`, {
    ...init,
    headers: {
      apikey: SERVICE_KEY,
      authorization: `Bearer ${SERVICE_KEY}`,
      'content-type': 'application/json',
      ...(init.headers || {}),
    },
  });
  if (!res.ok) {
    const txt = await res.text().catch(() => '');
    throw new Fail(500, `Error de base de datos (${res.status}): ${txt.slice(0, 140)}`);
  }
  if (res.status === 204 || res.status === 205) return undefined as T;
  const txt = await res.text();
  return (txt.trim() ? JSON.parse(txt) : undefined) as T;
}

async function signNegocioPath(storagePath: string): Promise<string | null> {
  // `negocio/…` o `storage://negocio/…` (como guarda el escritorio las imágenes de la hoja).
  const clean = storagePath.replace(/^storage:\/\//, '').replace(/^negocio\//, '').trim();
  if (!clean || clean.includes('..')) return null;
  const encoded = clean.split('/').map(encodeURIComponent).join('/');
  const res = await fetch(`${SUPABASE_URL}/storage/v1/object/sign/${NEGOCIO_BUCKET}/${encoded}`, {
    method: 'POST',
    headers: {
      apikey: SERVICE_KEY,
      authorization: `Bearer ${SERVICE_KEY}`,
      'content-type': 'application/json',
    },
    body: JSON.stringify({ expiresIn: 3600 }),
  });
  if (!res.ok) return null;
  const out = (await res.json()) as { signedURL?: string };
  return out.signedURL ? `${SUPABASE_URL}/storage/v1${out.signedURL}` : null;
}

async function uploadSignaturePng(docId: string, dataUri: string): Promise<string> {
  const m = /^data:image\/png;base64,([A-Za-z0-9+/=\s]+)$/.exec(dataUri.trim());
  if (!m) throw new Fail(400, 'La firma no es una imagen PNG válida.');
  const raw = atob(m[1].replace(/\s+/g, ''));
  if (raw.length > 240_000) throw new Fail(413, 'La firma pesa demasiado.');
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  const path = `signatures/${docId}.png`;
  const res = await fetch(`${SUPABASE_URL}/storage/v1/object/${NEGOCIO_BUCKET}/${path}`, {
    method: 'POST',
    headers: {
      apikey: SERVICE_KEY,
      authorization: `Bearer ${SERVICE_KEY}`,
      'content-type': 'image/png',
      'x-upsert': 'true',
    },
    body: bytes,
  });
  if (!res.ok) throw new Fail(500, 'No se pudo guardar la firma.');
  return path;
}

function buildPublicDoc(
  docRow: Record<string, unknown>,
  payments: Record<string, unknown>[],
  summary?: { acceptedAt: string; declinedAt: string },
): Record<string, unknown> {
  const src = (docRow.data && typeof docRow.data === 'object' ? docRow.data : {}) as Record<string, unknown>;
  const out: Record<string, unknown> = {};
  for (const key of PUBLIC_FIELDS) {
    if (src[key] !== undefined) out[key] = src[key];
  }
  out.type = docRow.type || src.type;
  out.number = docRow.number || src.number || '';
  const baseStatus = String(docRow.status || src.status || 'sent');
  out.status = summary?.acceptedAt
    ? 'accepted'
    : summary?.declinedAt
      ? 'declined'
      : baseStatus;
  out.updatedAt = String(docRow.server_updated_at || src.updatedAt || '');
  const payList = payments.length
    ? payments.map((p) => ({ amount: Number(p.amount) || 0, date: String(p.date || '') }))
    : Array.isArray(src.payments)
      ? (src.payments as Record<string, unknown>[]).map((p) => ({ amount: Number(p.amount) || 0, date: String(p.date || '') }))
      : [];
  out.payments = payList;
  return out;
}

/** Las rutas de Storage de la hoja (`negocio/…` o `storage://negocio/…`), que la página pública no
 *  puede abrir: recorre el árbol JSON y solo firma cadenas que sean exactamente una ruta de Storage
 *  (nunca URLs `https://` ya firmadas ni `data:`), en paralelo. */
const STORAGE_REF = /^(?:storage:\/\/)?negocio\/[A-Za-z0-9._/-]{3,200}$/;

function collectStorageRefs(node: unknown, refs: Set<string>): void {
  if (typeof node === 'string') {
    const trimmed = node.trim();
    if (STORAGE_REF.test(trimmed)) refs.add(trimmed);
    return;
  }
  if (Array.isArray(node)) {
    for (const item of node) collectStorageRefs(item, refs);
    return;
  }
  if (node && typeof node === 'object') {
    for (const val of Object.values(node as Record<string, unknown>)) {
      collectStorageRefs(val, refs);
    }
  }
}

function replaceStorageRefs(node: unknown, signed: Map<string, string>): unknown {
  if (typeof node === 'string') {
    const trimmed = node.trim();
    return signed.get(trimmed) ?? node;
  }
  if (Array.isArray(node)) {
    return node.map((item) => replaceStorageRefs(item, signed));
  }
  if (node && typeof node === 'object') {
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(node as Record<string, unknown>)) {
      out[k] = replaceStorageRefs(v, signed);
    }
    return out;
  }
  return node;
}

async function exposeStorageRefs<T>(payload: T): Promise<T> {
  const refs = new Set<string>();
  collectStorageRefs(payload, refs);
  if (refs.size === 0) return payload;
  const signed = new Map<string, string>();
  await Promise.all(
    [...refs].map(async (ref) => {
      const url = await signNegocioPath(ref);
      if (url) signed.set(ref, url);
    }),
  );
  if (signed.size === 0) return payload;
  return replaceStorageRefs(payload, signed) as T;
}

function summarizeEvents(events: Record<string, unknown>[]) {
  let viewedAt = '';
  let lastViewAt = 0;
  let views = 0;
  let acceptedAt = '';
  let name = '';
  let mode = '';
  let signaturePath = '';
  let declinedAt = '';
  let reason = '';

  for (const ev of events) {
    const t = String(ev.event_type || '');
    const at = String(ev.occurred_at || ev.created_at || '');
    if (t === 'viewed') {
      views += 1;
      if (!viewedAt || at < viewedAt) viewedAt = at;
      const ms = Date.parse(at) || 0;
      if (ms > lastViewAt) lastViewAt = ms;
    } else if (t === 'accepted') {
      acceptedAt = at;
      name = String(ev.actor_name || '');
      mode = String(ev.mode || 'typed');
      signaturePath = String(ev.signature_path || '');
    } else if (t === 'declined') {
      declinedAt = at;
      reason = String(ev.reason || '');
    }
  }
  return {
    views,
    viewedAt,
    lastViewAt,
    acceptedAt,
    name,
    mode,
    signaturePath,
    declinedAt,
    reason,
    publicResponse: { acceptedAt, name, mode, declinedAt, reason },
  };
}

function newEventId(): string {
  return `ev${Date.now().toString(36)}${crypto.randomUUID().replace(/-/g, '').slice(0, 10)}`;
}

Deno.serve(async (req) => {
  if (req.method === 'OPTIONS') return new Response(null, { status: 204, headers: corsHeaders(req) });
  if (req.method !== 'POST') return jsonRes(req, { error: 'Método no permitido.' }, 405);

  try {
    const body = (await req.json().catch(() => ({}))) as Record<string, unknown>;
    const token = String(body.token || '').trim();
    const action = String(body.action || '').trim();
    if (!SHARE_TOKEN.test(token)) throw new Fail(404, 'Este enlace no es válido.');
    if (action && action !== 'accept' && action !== 'decline') throw new Fail(400, 'Acción no válida.');

    const shares = await rest<Record<string, unknown>[]>(
      `crm_doc_shares?id=eq.${encodeURIComponent(token)}&deleted_at=is.null&limit=1`,
    );
    const share = shares[0];
    if (!share || share.revoked_at) {
      throw new Fail(410, 'Este enlace ya no está disponible. Pide uno nuevo a quien te lo envió.');
    }
    if (share.expires_at && Date.parse(String(share.expires_at)) < Date.now()) {
      throw new Fail(410, 'Este enlace caducó. Pide uno nuevo a quien te lo envió.');
    }

    const passwordHash = String(share.password_hash || '');
    if (passwordHash) {
      const given = String(body.password ?? '');
      if (!given) return jsonRes(req, { needsPassword: true }, 401);
      const ip = req.headers.get('x-forwarded-for')?.split(',')[0]?.trim() || 'anon';
      if (!checkRateLimit(`${ip}|${token}`)) {
        throw new Fail(429, 'Demasiados intentos. Espera un minuto.');
      }
      const computed = await hashSharePassword(given, String(share.salt || ''));
      if (!constantTimeEqual(computed, passwordHash)) {
        return jsonRes(req, { needsPassword: true, error: 'Contraseña incorrecta.' }, 401);
      }
    }

    const docId = String(share.doc_id || '');
    const [docs, payments, events, settingsRows] = await Promise.all([
      rest<Record<string, unknown>[]>(`crm_docs?id=eq.${encodeURIComponent(docId)}&deleted_at=is.null&limit=1`),
      rest<Record<string, unknown>[]>(`crm_doc_payments?doc_id=eq.${encodeURIComponent(docId)}&deleted_at=is.null&order=date.asc`),
      rest<Record<string, unknown>[]>(`crm_doc_events?doc_id=eq.${encodeURIComponent(docId)}&deleted_at=is.null&order=occurred_at.asc`),
      rest<Record<string, unknown>[]>(`crm_settings?id=eq.default&limit=1`),
    ]);

    const doc = docs[0];
    if (!doc) throw new Fail(410, 'Este documento ya no existe.');
    const summary = summarizeEvents(events);
    const docType = String(doc.type || '');

    if (!action) {
      const now = Date.now();
      const shouldLogView = body.own !== true && (!summary.lastViewAt || now - summary.lastViewAt > VIEW_GAP_MS);
      const viewTask = shouldLogView
        ? rest('crm_doc_events', {
            method: 'POST',
            headers: { Prefer: 'return=minimal' },
            body: JSON.stringify({
              id: newEventId(),
              doc_id: docId,
              event_type: 'viewed',
              occurred_at: new Date(now).toISOString(),
            }),
          }).catch(() => {})
        : Promise.resolve();
      const settingsData = (settingsRows[0]?.data || {}) as Record<string, unknown>;
      const drawnTask =
        summary.acceptedAt && summary.mode === 'drawn' && summary.signaturePath
          ? signNegocioPath(summary.signaturePath)
          : Promise.resolve(null);
      const rawPayload = {
        doc: buildPublicDoc(doc, payments, summary),
        business: { name: String(settingsData.name || ''), logo: String(settingsData.logo || '') },
        response: summary.publicResponse,
      };
      const [exposed, drawn] = await Promise.all([exposeStorageRefs(rawPayload), drawnTask, viewTask]);
      return jsonRes(req, { ...exposed, drawn });
    }

    if (!SIGNABLE.has(docType)) throw new Fail(400, 'Este documento no se firma.');
    if (doc.status === 'void' || doc.status === 'draft') throw new Fail(400, 'Este documento ya no está disponible para responder.');
    if (summary.acceptedAt || summary.declinedAt) throw new Fail(409, 'Este documento ya fue respondido.');

    const nowIso = new Date().toISOString();
    const srcData = (doc.data && typeof doc.data === 'object' ? doc.data : {}) as Record<string, unknown>;

    if (action === 'accept') {
      const signerName = String(body.name || '').trim().slice(0, 80);
      if (!signerName) throw new Fail(400, 'Escribe tu nombre completo.');
      const mode = body.mode === 'drawn' ? 'drawn' : 'typed';
      let signaturePath = '';
      if (mode === 'drawn') {
        // La página pública manda la firma dibujada como `image` (antes se buscaba en `drawn`).
        signaturePath = await uploadSignaturePng(docId, String(body.image || body.drawn || ''));
      }
      await rest('crm_doc_events', {
        method: 'POST',
        headers: { Prefer: 'return=minimal' },
        body: JSON.stringify({
          id: newEventId(),
          doc_id: docId,
          event_type: 'accepted',
          actor_name: signerName,
          mode,
          signature_path: signaturePath,
          occurred_at: nowIso,
        }),
      });
      const [drawnUrl] = await Promise.all([
        signaturePath ? signNegocioPath(signaturePath) : Promise.resolve(null),
        rest(`crm_docs?id=eq.${encodeURIComponent(docId)}`, {
          method: 'PATCH',
          headers: { Prefer: 'return=minimal' },
          body: JSON.stringify({
            status: 'accepted',
            data: { ...srcData, status: 'accepted', updatedAt: nowIso },
          }),
        }),
      ]);
      return jsonRes(req, {
        ok: true,
        status: 'accepted',
        updatedAt: nowIso,
        response: { acceptedAt: nowIso, name: signerName, mode, declinedAt: '', reason: '' },
        drawn: drawnUrl,
      });
    }

    // action === 'decline'
    const reason = String(body.reason || '').trim().slice(0, 500);
    await rest('crm_doc_events', {
      method: 'POST',
      headers: { Prefer: 'return=minimal' },
      body: JSON.stringify({
        id: newEventId(),
        doc_id: docId,
        event_type: 'declined',
        reason,
        occurred_at: nowIso,
      }),
    });
    await rest(`crm_docs?id=eq.${encodeURIComponent(docId)}`, {
      method: 'PATCH',
      headers: { Prefer: 'return=minimal' },
      body: JSON.stringify({
        status: 'declined',
        data: { ...srcData, status: 'declined', updatedAt: nowIso },
      }),
    });
    return jsonRes(req, {
      ok: true,
      status: 'declined',
      updatedAt: nowIso,
      response: { acceptedAt: '', name: '', mode: '', declinedAt: nowIso, reason },
    });
  } catch (err) {
    if (err instanceof Fail) {
      return jsonRes(req, { error: err.message, ...(err.extra || {}) }, err.status);
    }
    console.error('public-doc', err);
    return jsonRes(req, { error: 'No se pudo procesar la solicitud.' }, 500);
  }
});
