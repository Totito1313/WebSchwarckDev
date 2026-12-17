// Prueba de los avisos a los teléfonos sin red:
//   node --experimental-transform-types --no-warnings supabase/functions/portal/prueba.mjs
// Arranca la función entera con la base de mentira y unos Google de mentira que comprueban la firma.
import assert from 'node:assert/strict';
import { install } from '../_pruebas/postgrest.mjs';

const BASE = 'https://x.supabase.co';
const b64 = (buf) => Buffer.from(buf).toString('base64');
const pair = await crypto.subtle.generateKey({ name: 'RSASSA-PKCS1-v1_5', modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' }, true, ['sign', 'verify']);
const pem = `-----BEGIN PRIVATE KEY-----\n${b64(await crypto.subtle.exportKey('pkcs8', pair.privateKey)).match(/.{1,64}/g).join('\n')}\n-----END PRIVATE KEY-----\n`;
const account = { type: 'service_account', project_id: 'prueba-123', client_email: 'avisos@prueba-123.iam.gserviceaccount.com', private_key: pem, token_uri: 'https://malo.example/robar' };

let handler;
globalThis.Deno = { env: { get: (k) => ({ SUPABASE_URL: BASE, SUPABASE_SERVICE_ROLE_KEY: 'svc', SUPABASE_ANON_KEY: 'anon', FCM_SERVICE_ACCOUNT: JSON.stringify(account) })[k] ?? '' }, serve: (fn) => (handler = fn) };

const CAFE = '11111111-1111-4111-8111-111111111111';
const [LAURA, CARLOS, EVA, YO, EX] = ['aaaaaaaa', 'bbbbbbbb', 'cccccccc', 'dddddddd', 'eeeeeeee'].map((x) => `${x}-0000-4000-8000-000000000000`);
const member = (user_id, extra = {}) => ({ client_id: CAFE, user_id, role: 'member', prefs: {}, hidden: [], perms: null, ...extra });
const phone = (token, user_id, is_admin = false) => ({ token, user_id, is_admin });
const db = {
  portal_push: [],
  portal_clients: [{ id: CAFE, name: 'Café Aroma', hidden: [], perms: {}, archived: false }],
  portal_members: [member(LAURA, { role: 'owner' }), member(CARLOS, { prefs: { mute: ['mensajes'] } }), member(EVA, { prefs: { dnd: { pausedUntil: new Date(Date.now() + 3_600_000).toISOString() } } })],
  portal_devices: [phone('tel-laura', LAURA), phone('tel-laura-viejo', LAURA), phone('tel-carlos', CARLOS), phone('tel-eva', EVA), phone('tel-yo', YO, true), phone('tel-ex', EX, true)],
};
const users = { [YO]: { id: YO, app_metadata: { role: 'admin' }, user_metadata: {} }, [EX]: { id: EX, app_metadata: {}, user_metadata: {} } };
install(db, { portal_settings: () => ({ portal_hook_secret: 'gancho-secreto', portal_vapid_public: 'x', portal_vapid_private: 'y' }) });

const inner = globalThis.fetch;
const google = { asks: 0, sent: [], failNext: 0 };
const reply = (v, status = 200) => new Response(JSON.stringify(v), { status });
globalThis.fetch = async (url, init = {}) => {
  const u = new URL(url);
  if (u.host === 'oauth2.googleapis.com') {
    google.asks += 1;
    const jwt = new URLSearchParams(init.body).get('assertion');
    const [head, body, sig] = jwt.split('.');
    assert.ok(await crypto.subtle.verify('RSASSA-PKCS1-v1_5', pair.publicKey, Buffer.from(sig, 'base64url'), Buffer.from(`${head}.${body}`)), 'la firma no vale');
    const claims = JSON.parse(Buffer.from(body, 'base64url'));
    assert.deepEqual([claims.iss, claims.aud, claims.scope, claims.exp - claims.iat], [account.client_email, 'https://oauth2.googleapis.com/token', 'https://www.googleapis.com/auth/firebase.messaging', 3600]);
    return reply({ access_token: 'permiso', expires_in: 3599 });
  }
  if (u.host === 'fcm.googleapis.com') {
    assert.equal(u.pathname, '/v1/projects/prueba-123/messages:send');
    assert.equal(init.headers.authorization, 'Bearer permiso');
    if (google.failNext-- > 0) return reply({ error: { status: 'UNAVAILABLE' } }, 503);
    const { message } = JSON.parse(init.body);
    if (message.token === 'tel-laura-viejo') return reply({ error: { status: 'NOT_FOUND', details: [{ errorCode: 'UNREGISTERED' }] } }, 404);
    google.sent.push(message);
    return reply({ name: 'ok' });
  }
  const uid = /^\/auth\/v1\/admin\/users\/(.+)$/.exec(u.pathname)?.[1];
  if (uid) return uid in users ? reply(users[uid]) : reply({}, 404);
  if (u.pathname === '/auth/v1/user') return reply({ id: LAURA, email: 'laura@cafearoma.example', app_metadata: {} });
  if (init.method === 'DELETE') {
    const token = u.searchParams.get('token')?.slice(3);
    db.portal_devices = db.portal_devices.filter((d) => d.token !== token);
    return new Response(null, { status: 200 });
  }
  return inner(url, init);
};

await import('./index.ts');
const post = async (body, headers = { 'x-portal-hook': 'gancho-secreto' }) => {
  google.sent = [];
  const res = await handler(new Request(`${BASE}/functions/v1/portal`, { method: 'POST', headers, body: JSON.stringify(body) }));
  return { status: res.status, body: await res.json(), to: google.sent.map((m) => m.token).sort() };
};
const event = (table, record, extra = {}) => post({ action: 'event', table, op: 'INSERT', record: { id: 'r1', client_id: CAFE, notify: true, ...record }, old: null, actor: 'studio', ...extra });
const it = async (what, fn) => {
  await fn();
  console.log(`OK  ${what}`);
};

await it('un mensaje del estudio llega a quien debe: ni a quien lo silenció ni a quien está en No molestar', async () => {
  const r = await event('portal_comments', { from_studio: true, target: 'content', target_id: 'c1', body: 'Ya está el reel' });
  assert.deepEqual(r.to, ['tel-laura']);
  assert.equal(r.body.phones, 1);
  const m = google.sent[0];
  assert.deepEqual(m.android, { priority: 'HIGH', ttl: '86400s', restricted_package_name: 'com.schwarckdev.portal' });
  assert.equal(m.notification, undefined, 'tiene que ser silencioso: lo enseña la app');
  assert.deepEqual(JSON.parse(m.data.aviso), { title: 'Schwarck te respondió', body: 'Ya está el reel', url: `/cliente-nuevo/?p=${CAFE}#/hilo/content/c1`, tag: 'comment-c1', urgent: false, user: LAURA });
});
await it('el teléfono donde ya no está la app se olvida', () => assert.ok(!db.portal_devices.some((d) => d.token === 'tel-laura-viejo')));
await it('lo urgente pasa el No molestar', async () => {
  const r = await event('portal_tasks', { title: 'Logo', priority: 'high', status: 'pending' });
  assert.deepEqual(r.to, ['tel-carlos', 'tel-eva', 'tel-laura']);
  assert.ok(JSON.parse(google.sent[0].data.aviso).urgent);
});
await it('lo del cliente va al estudio, y no a quien dejó de serlo', async () => {
  const r = await event('portal_comments', { from_studio: false, author: 'Laura', target: 'portal', target_id: CAFE, body: 'Hola' }, { actor: 'client' });
  assert.deepEqual(r.to, ['tel-yo']);
});
await it('si Google tropieza, se intenta otra vez; el permiso se pide una sola vez', async () => {
  google.failNext = 1;
  const r = await event('portal_comments', { from_studio: true, target: 'content', target_id: 'c1', body: 'Otra' });
  assert.deepEqual(r.to, ['tel-laura']);
  assert.equal(google.asks, 1);
});
await it('la prueba desde la app solo llega a quien la pide', async () => {
  const r = await post({ action: 'test' }, { authorization: 'Bearer sesion' });
  assert.deepEqual([r.status, r.to, r.body.phones], [200, ['tel-laura'], 1]);
});
await it('sin el secreto del gancho no se avisa a nadie', async () => {
  const r = await post({ action: 'event', table: 'portal_comments', op: 'INSERT', record: {}, actor: 'studio' }, {});
  assert.deepEqual([r.status, r.to], [401, []]);
});
await it('la app puede saber si hay avisos al instante', async () => {
  const res = await handler(new Request(`${BASE}/functions/v1/portal?action=vapid`));
  assert.equal((await res.json()).phones, true);
});
const { readAccount } = await import('./fcm.ts');
await it('una cuenta mal pegada no rompe nada', () => {
  const quiet = console.error;
  console.error = () => {};
  assert.deepEqual([readAccount(''), readAccount('{'), readAccount('{"project_id":"x"}')], [null, null, null]);
  console.error = quiet;
});
console.log('\nAvisos a los teléfonos: todo bien.');
