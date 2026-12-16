// Prueba de negocio-api sin red: `node supabase/functions/negocio-api/prueba.mjs`.
// Llama a la función como lo haría otra app, con la base de mentira de `_pruebas/postgrest.mjs`.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { install, row } from '../_pruebas/postgrest.mjs';

const BASE = 'https://x.supabase.co';
globalThis.Deno = { env: { get: (k) => ({ SUPABASE_URL: BASE, SUPABASE_SERVICE_ROLE_KEY: 'svc' })[k] ?? '' }, serve: () => {} };
const db = {
  crm_brands: [row('mbrd_uno1', { name: 'Uno', hashtags: '#uno', spaceId: 'space_pbr', colors: { primary: '#111111' }, pillars: 'A\nB' }, { name: 'Uno' }), row('mbrd_dos2', { name: 'Dos' }, { name: 'Dos' })],
  crm_campaigns: [row('mcmp_ver1', { name: 'Verano', brandId: 'mbrd_uno1', status: 'active' }, { name: 'Verano', brand_id: 'mbrd_uno1', status: 'active' })],
  crm_posts: [],
};
const LIMITED = { limit: 120, remaining: 119, limited: false, retry_after: 60 };
const token = (c) => `nk_${c.repeat(43)}`;
const keys = {
  [token('t')]: { id: 'k-todo', name: 'Todo', scopes: ['marcas:leer', 'marcas:escribir', 'campanas:leer', 'campanas:escribir', 'publicaciones:leer', 'publicaciones:escribir', 'publicaciones:publicar', 'resultados:escribir'], ...LIMITED },
  [token('e')]: { id: 'k-escribe', name: 'Ideas', scopes: ['publicaciones:leer', 'publicaciones:escribir'], ...LIMITED },
  [token('r')]: { id: 'k-result', name: 'Métricas', scopes: ['publicaciones:leer', 'resultados:escribir'], ...LIMITED },
  [token('l')]: { id: 'k-lleno', name: 'Llena', scopes: ['marcas:leer'], ...LIMITED, remaining: 0, limited: true, retry_after: 12 },
};
const fake = install(db, { negocio_api_check: ({ p_token }) => keys[p_token] ?? null });

const { serve, show, RESOURCES, SCOPES } = await import('./index.ts');
const call = async (method, path, { key = 't', body, raw } = {}) => {
  const res = await serve(new Request(`${BASE}/functions/v1/negocio-api${path}`, { method, headers: key ? { authorization: `Bearer ${token(key)}` } : {}, body: raw ?? (body === undefined ? undefined : JSON.stringify(body)) }));
  return { status: res.status, headers: res.headers, body: res.status === 204 ? null : await res.json() };
};
const post = (extra = {}) => ({ titulo: 'Reel', marca: 'mbrd_uno1', fecha: '2026-12-20', ...extra });
let n = 0;
const it = async (what, fn) => {
  await fn();
  n += 1;
  console.log(`OK  ${what}`);
};

await it('sin llave, con una inventada y con una al límite', async () => {
  let r = await call('GET', '/v1', { key: null });
  assert.equal(r.status, 401);
  assert.equal(r.headers.get('www-authenticate'), 'Bearer');
  r = await call('GET', '/v1', { key: 'z' });
  assert.deepEqual([r.status, r.body.error.codigo], [401, 'llave_no_vale']);
  r = await call('GET', '/v1/marcas', { key: 'l' });
  assert.deepEqual([r.status, r.headers.get('retry-after')], [429, '12']);
});
await it('la portada dice quién es y qué puede; sin CORS', async () => {
  const r = await call('GET', '/v1', { key: 'e' });
  assert.deepEqual([r.status, r.body.llave, r.body.permisos.length], [200, 'Ideas', 2]);
  assert.equal(r.headers.get('access-control-allow-origin'), null);
  assert.equal(r.headers.get('x-ratelimit-remaining'), '119');
});
await it('leer marcas, con permiso y sin él', async () => {
  const r = await call('GET', '/v1/marcas');
  assert.deepEqual(r.body.datos.map((b) => b.nombre), ['Dos', 'Uno']);
  assert.deepEqual(r.body.datos[1].pilares, ['A', 'B']);
  assert.equal((await call('GET', '/v1/marcas', { key: 'e' })).status, 403);
  assert.equal((await call('GET', '/v1/marcas/mbrd_nada')).status, 404);
});
let id;
await it('crear una publicación: con los datos del escritorio', async () => {
  const r = await call('POST', '/v1/publicaciones', { key: 'e', body: post({ campana: 'mcmp_ver1', papel: 'conversion', estado: 'guion' }) });
  assert.equal(r.status, 201, JSON.stringify(r.body));
  id = r.body.id;
  const saved = db.crm_posts.find((x) => x.id === id);
  assert.match(id, /^mpst_[0-9a-f]{32}$/);
  assert.deepEqual([saved.title, saved.brand_id, saved.campaign_id, saved.status, saved.date], ['Reel', 'mbrd_uno1', 'mcmp_ver1', 'guion', '2026-12-20']);
  assert.deepEqual([saved.data.role, saved.data.time, saved.data.hashtags, saved.data.spaceId, saved.data.origin, saved.data.originName], ['bof', '12:00', '#uno', 'space_pbr', 'api', 'Ideas']);
  assert.equal(r.body.papel, 'conversion');
});
await it('reintentar con la misma referencia no duplica; otra llave sí crea la suya', async () => {
  const a = await call('POST', '/v1/publicaciones', { body: post({ referencia: 'zap-1' }) });
  const b = await call('POST', '/v1/publicaciones', { body: post({ referencia: 'zap-1', titulo: 'Otro' }) });
  assert.deepEqual([a.status, b.status, a.body.id === b.body.id, b.body.titulo], [201, 200, true, 'Reel']);
  const c = await call('POST', '/v1/publicaciones', { key: 'e', body: post({ referencia: 'zap-1' }) });
  assert.notEqual(c.body.id, a.body.id);
});
await it('varias a la vez: todo o nada, con el porqué de cada una', async () => {
  const before = db.crm_posts.length;
  const r = await call('POST', '/v1/publicaciones', { body: [post(), post({ fecha: '2026-02-30', formato: 'tiktok' }), post({ marca: 'mbrd_nada' }), post({ raro: 1 })] });
  assert.equal(r.status, 422);
  assert.deepEqual(Object.keys(r.body.error.campos), ['1', '2', '3']);
  assert.ok(r.body.error.campos['1'].fecha && r.body.error.campos['1'].formato && r.body.error.campos['2'].marca && r.body.error.campos['3'].raro);
  assert.equal(db.crm_posts.length, before);
  const ok = await call('POST', '/v1/publicaciones', { body: [post({ fecha: '2026-12-21' }), post({ fecha: '2026-12-22' })] });
  assert.deepEqual([ok.status, ok.body.creadas], [201, 2]);
  assert.equal((await call('POST', '/v1/publicaciones', { body: [] })).status, 422);
  assert.equal((await call('POST', '/v1/publicaciones', { body: Array(61).fill(post()) })).status, 422);
});
await it('publicar es un permiso aparte', async () => {
  assert.equal((await call('POST', '/v1/publicaciones', { key: 'e', body: post({ estado: 'publicado' }) })).status, 403);
  assert.equal((await call('PATCH', `/v1/publicaciones/${id}`, { key: 'e', body: { estado: 'aprobado' } })).status, 403);
  assert.equal((await call('PATCH', `/v1/publicaciones/${id}`, { body: { estado: 'publicado' } })).body.estado, 'publicado');
  // Ya publicada, quien solo escribe ideas no la toca.
  assert.equal((await call('PATCH', `/v1/publicaciones/${id}`, { key: 'e', body: { titulo: 'X' } })).status, 403);
});
await it('apuntar resultados: solo eso, y se completan', async () => {
  let r = await call('PATCH', `/v1/publicaciones/${id}`, { key: 'r', body: { resultados: { alcance: 1500, me_gusta: 90 }, enlace: 'https://instagram.com/p/x' } });
  assert.deepEqual([r.status, r.body.resultados], [200, { alcance: 1500, me_gusta: 90 }]);
  r = await call('PATCH', `/v1/publicaciones/${id}`, { key: 'r', body: { resultados: { alcance: 1600 } } });
  assert.deepEqual(r.body.resultados, { alcance: 1600, me_gusta: 90 });
  assert.equal(db.crm_posts.find((x) => x.id === id).data.metrics.reach, 1600);
  assert.equal((await call('PATCH', `/v1/publicaciones/${id}`, { key: 'r', body: { titulo: 'X' } })).status, 403);
  assert.equal((await call('PATCH', `/v1/publicaciones/${id}`, { key: 'r', body: { resultados: { alcance: -1 } } })).status, 422);
  assert.equal((await call('PATCH', `/v1/publicaciones/${id}`, { key: 'r', body: { resultados: { vistas: 1 } } })).status, 422);
  assert.equal((await call('POST', '/v1/publicaciones', { key: 'r', body: post() })).status, 403);
});
await it('editar solo cambia lo que viene y no pisa un cambio de otro', async () => {
  const before = structuredClone(db.crm_posts.find((x) => x.id === id).data);
  const r = await call('PATCH', `/v1/publicaciones/${id}`, { body: { copy: 'Nuevo' } });
  const after = db.crm_posts.find((x) => x.id === id).data;
  assert.equal(r.body.copy, 'Nuevo');
  assert.deepEqual({ ...after, copyIg: '', updatedAt: '' }, { ...before, updatedAt: '' });
  fake.loseNextPatch = true;
  const late = await call('PATCH', `/v1/publicaciones/${id}`, { body: { copy: 'Tarde' } });
  assert.deepEqual([late.status, late.body.error.codigo], [409, 'cambio_mientras']);
  assert.equal((await call('PATCH', `/v1/publicaciones/${id}`, { body: { titulo: null } })).status, 422);
  assert.equal((await call('PATCH', `/v1/publicaciones/${id}`, { body: { referencia: 'x' } })).status, 422);
});
await it('las páginas dan todas, en orden y sin repetir', async () => {
  const seen = [];
  let cursor = null;
  do {
    const r = await call('GET', `/v1/publicaciones?limite=2&desde=2026-12-01${cursor ? `&cursor=${cursor}` : ''}`);
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.ok(r.body.datos.length <= 2);
    seen.push(...r.body.datos);
    cursor = r.body.siguiente;
  } while (cursor);
  assert.equal(seen.length, db.crm_posts.length);
  assert.equal(new Set(seen.map((x) => x.id)).size, seen.length);
  assert.deepEqual(seen.map((x) => x.fecha), seen.map((x) => x.fecha).toSorted());
});
await it('los filtros: los buenos filtran y los malos avisan', async () => {
  assert.deepEqual((await call('GET', '/v1/publicaciones?estado=publicado')).body.datos.map((x) => x.id), [id]);
  assert.equal((await call('GET', '/v1/publicaciones?marca=mbrd_dos2')).body.datos.length, 0);
  for (const bad of ['desde=ayer', 'estado=volando', 'marca=a', 'limite=0', 'limite=500', 'cursor=roto', 'color=rojo', 'cambiadas_desde=nunca', 'constructor=1']) assert.equal((await call('GET', `/v1/publicaciones?${bad}`)).status, 422, bad);
  assert.equal((await call('GET', '/v1/publicaciones?marca=mbrd_uno1%22)%26or=(id.gt.a')).status, 422);
});
await it('campañas y marcas: crear y editar', async () => {
  const c = await call('POST', '/v1/campanas', { body: { nombre: 'Otoño', marca: 'mbrd_uno1', estado: 'en_marcha', plataforma: 'meta', tipo_campana: 'lanzamiento', tipo_presupuesto: 'total', desde: '2026-12-01', hasta: '2026-12-31', presupuesto: 100, tipo: 'ventas', enlace: 'https://uno.co/otono', metricas: { impresiones: 2459, resultados: 13 }, anuncios: [{ nombre: 'Video 1', gastado: 63.78, resultados: 13 }], mensual: [{ mes: '2026-12', gastado: 63.78, resultados: 13 }] } });
  assert.deepEqual([c.body.tipo, c.body.enlace, c.body.plataforma, c.body.tipo_campana, c.body.metricas.impressions, c.body.anuncios.length, c.body.mensual.length], ['ventas', 'https://uno.co/otono', 'meta', 'lanzamiento', 2459, 1, 1]);
  assert.equal((await call('PATCH', `/v1/campanas/${c.body.id}`, { body: { estado: 'pausada' } })).body.estado, 'pausada');
  assert.equal((await call('PATCH', `/v1/campanas/${c.body.id}`, { body: { estado: 'en_marcha' } })).body.estado, 'en_marcha');
  assert.equal((await call('PATCH', `/v1/campanas/${c.body.id}`, { body: { tipo: 'fama' } })).status, 422);
  assert.equal((await call('PATCH', `/v1/campanas/${c.body.id}`, { body: { enlace: 'javascript:alert(1)' } })).status, 422);
  const saved = db.crm_campaigns.find((x) => x.id === c.body.id);
  assert.deepEqual([c.status, saved.status, saved.start_date, saved.end_date, saved.data.budget, saved.data.spaceId, saved.data.objective], [201, 'active', '2026-12-01', '2026-12-31', 100, 'space_pbr', 'sales']);
  assert.equal((await call('PATCH', `/v1/campanas/${c.body.id}`, { body: { hasta: '2026-11-01' } })).status, 422);
  const b = await call('POST', '/v1/marcas', { body: { nombre: 'Tres', colores: { principal: '#ABCDEF' }, pilares: ['X', 'Y'] } });
  assert.deepEqual([b.status, b.body.colores.principal, b.body.colores.acento, b.body.pilares], [201, '#abcdef', '#1f9d46', ['X', 'Y']]);
  assert.equal((await call('PATCH', `/v1/marcas/${b.body.id}`, { body: { colores: { principal: 'rojo' } } })).status, 422);
});
await it('lo que no existe, lo que no se puede y el cuerpo roto', async () => {
  assert.equal((await call('DELETE', `/v1/publicaciones/${id}`)).status, 405);
  assert.equal((await call('GET', '/v1/clientes')).status, 404);
  assert.equal((await call('GET', '/v2/marcas')).status, 404);
  assert.equal((await call('GET', '/v1/constructor')).status, 404);
  assert.equal((await call('POST', '/v1/marcas', { raw: '{roto' })).status, 400);
  assert.equal((await call('POST', '/v1/marcas', { body: null })).status, 422);
  assert.equal((await call('POST', '/v1/marcas', { raw: `"${'a'.repeat(1_000_001)}"` })).status, 413);
  assert.equal((await call('OPTIONS', '/v1', { key: null })).status, 204);
});
await it('lo que se enseña son los campos de la guía, ni uno más', async () => {
  const out = show(RESOURCES.publicaciones, { id: 'mpst_abc', data: { title: 'A', secreto: 'no', status: 'idea' } });
  assert.deepEqual(Object.keys(out), ['id', ...RESOURCES.publicaciones.fields.map((f) => f.api), 'creada', 'cambiada']);
});
await it('las dos guías nombran cada campo, cada valor y cada permiso', async () => {
  for (const name of ['guia-ia-negocio.md', 'api-negocio.md']) {
    const guide = readFileSync(new URL(`../../../docs/${name}`, import.meta.url), 'utf8');
    const says = (word) => assert.ok(new RegExp('[`{ ,]' + word + '[`} ,]').test(guide), `${name} no dice «${word}»`);
    for (const s of SCOPES) says(s);
    for (const [res, { fields }] of Object.entries(RESOURCES)) {
      assert.ok(guide.includes(`/v1/${res}`), `${name} no dice /v1/${res}`);
      for (const f of fields) {
        says(f.api);
        if (f.api !== 'categoria' || name === 'guia-ia-negocio.md') for (const v of Object.keys(f.values ?? {})) says(v);
      }
    }
    assert.ok(!/nk_[A-Za-z0-9_-]{20}/.test(guide), `${name} no lleva llaves`);
  }
});
console.log(`TODO OK: ${n} grupos`);
