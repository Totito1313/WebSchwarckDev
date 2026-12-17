// Avisos al instante en la app del teléfono, por Firebase Cloud Messaging (HTTP v1).
//
// Se manda un mensaje silencioso con el aviso dentro: Android despierta la app, aunque esté
// cerrada, y es ella quien lo enseña (así respeta lo que la persona eligió en ese teléfono y
// no lo repite cuando revisa por su cuenta). Ver mobile/src/lib/push.ts.
//
// La cuenta de servicio de Firebase es el secreto FCM_SERVICE_ACCOUNT de las funciones: el JSON
// entero que da la consola de Firebase. Sin él no se manda nada a los teléfonos y todo lo demás
// sigue igual.

export type Phone = { token: string; user_id: string };
export type PhoneMessage = { title: string; body?: string; url?: string; tag?: string };
export type Account = { project_id: string; client_email: string; private_key: string };
export type PhoneResult = 'sent' | 'gone' | 'failed';

const SCOPE = 'https://www.googleapis.com/auth/firebase.messaging';
const TOKEN_URL = 'https://oauth2.googleapis.com/token';
const PACKAGE = 'com.schwarckdev.portal';
const enc = new TextEncoder();

/** La cuenta de servicio, o null si falta o no es una de verdad. */
export function readAccount(raw: string | undefined): Account | null {
  if (!raw?.trim()) return null;
  try {
    const a = JSON.parse(raw) as Partial<Account>;
    const ok = /^[a-z0-9-]{4,40}$/.test(a.project_id ?? '') && /@[a-z0-9.-]+\.gserviceaccount\.com$/.test(a.client_email ?? '') && /BEGIN PRIVATE KEY/.test(a.private_key ?? '');
    if (ok) return { project_id: a.project_id!, client_email: a.client_email!, private_key: a.private_key! };
  } catch {
    // Se avisa abajo, sin enseñar lo que había.
  }
  console.error('FCM_SERVICE_ACCOUNT no es el JSON de una cuenta de servicio de Firebase.');
  return null;
}

const b64url = (bytes: Uint8Array) => {
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
};

/** El pase firmado que Google cambia por un permiso de una hora. */
export async function signedJwt(account: Account, nowS = Math.floor(Date.now() / 1000)): Promise<string> {
  const der = Uint8Array.from(atob(account.private_key.replace(/-----[^-]+-----/g, '').replace(/\s+/g, '')), (c) => c.charCodeAt(0));
  const key = await crypto.subtle.importKey('pkcs8', der, { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' }, false, ['sign']);
  const part = (o: unknown) => b64url(enc.encode(JSON.stringify(o)));
  const text = `${part({ alg: 'RS256', typ: 'JWT' })}.${part({ iss: account.client_email, scope: SCOPE, aud: TOKEN_URL, iat: nowS, exp: nowS + 3600 })}`;
  const sig = new Uint8Array(await crypto.subtle.sign('RSASSA-PKCS1-v1_5', key, enc.encode(text)));
  return `${text}.${b64url(sig)}`;
}

// Se guarda la petición, no solo el resultado: varios teléfonos a la vez piden un solo permiso.
let pass: { token: Promise<string>; until: number } | null = null;
async function askGoogle(account: Account): Promise<string> {
  const res = await fetch(TOKEN_URL, {
    method: 'POST',
    headers: { 'content-type': 'application/x-www-form-urlencoded' },
    body: new URLSearchParams({ grant_type: 'urn:ietf:params:oauth:grant-type:jwt-bearer', assertion: await signedJwt(account) }),
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok || !data.access_token) throw new Error(`Google no dio permiso para avisar (${res.status} ${data.error ?? ''}).`);
  return data.access_token;
}
function accessToken(account: Account): Promise<string> {
  if (!pass || pass.until < Date.now()) {
    // Dura una hora; se renueva a los 55 minutos. Si falla, la próxima vez se pide de nuevo.
    const mine = { token: askGoogle(account), until: Date.now() + 55 * 60_000 };
    mine.token.catch(() => {
      if (pass === mine) pass = null;
    });
    pass = mine;
  }
  return pass.token;
}

/** Lo que viaja: todo en un solo dato de texto, que es lo que admite Firebase. */
export function phoneBody(phone: Phone, message: PhoneMessage, urgent: boolean) {
  const aviso = { title: message.title.slice(0, 160), body: (message.body ?? '').slice(0, 400), url: message.url ?? '', tag: message.tag ?? '', urgent, user: phone.user_id };
  return {
    message: {
      token: phone.token,
      // Prioridad alta: sin ella, Android lo guarda hasta que alguien encienda la pantalla.
      android: { priority: 'HIGH', ttl: '86400s', restricted_package_name: PACKAGE },
      data: { aviso: JSON.stringify(aviso) },
    },
  };
}

async function sendOne(account: Account, phone: Phone, message: PhoneMessage, urgent: boolean): Promise<PhoneResult> {
  const post = async () =>
    await fetch(`https://fcm.googleapis.com/v1/projects/${account.project_id}/messages:send`, {
      method: 'POST',
      headers: { authorization: `Bearer ${await accessToken(account)}`, 'content-type': 'application/json' },
      body: JSON.stringify(phoneBody(phone, message, urgent)),
    });
  let res = await post();
  if (res.status === 401 || res.status === 429 || res.status >= 500) {
    // Un permiso caducado o un tropiezo de Google: se intenta una vez más.
    await res.body?.cancel();
    if (res.status === 401) pass = null;
    else await new Promise((r) => setTimeout(r, 800));
    res = await post();
  }
  if (res.ok) {
    await res.body?.cancel();
    return 'sent';
  }
  const error = (await res.json().catch(() => ({})))?.error;
  const code = error?.details?.find?.((d: { errorCode?: string }) => d.errorCode)?.errorCode ?? error?.status;
  // La app se quitó de ese teléfono, o el registro es de otro proyecto: ya no sirve.
  if (res.status === 404 || code === 'UNREGISTERED' || code === 'SENDER_ID_MISMATCH') return 'gone';
  console.error('fcm', res.status, code);
  return 'failed';
}

/** Manda el aviso a esos teléfonos. `gone` son los registros que hay que borrar. */
export async function sendToPhones(account: Account, phones: Phone[], message: PhoneMessage, urgent = false): Promise<{ sent: number; failed: number; gone: string[] }> {
  const results = await Promise.all(
    phones.map((p) =>
      sendOne(account, p, message, urgent).catch((err): PhoneResult => {
        console.error('fcm', err instanceof Error ? err.message : err);
        return 'failed';
      })),
  );
  return {
    sent: results.filter((r) => r === 'sent').length,
    failed: results.filter((r) => r === 'failed').length,
    gone: phones.filter((_, i) => results[i] === 'gone').map((p) => p.token),
  };
}
