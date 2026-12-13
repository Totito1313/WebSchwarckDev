// Prueba de negocio-mcp sin red: `node supabase/functions/negocio-mcp/prueba.mjs`.
// Llama a las herramientas como Claude, con la base de mentira de `_pruebas/postgrest.mjs`.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { install, row } from '../_pruebas/postgrest.mjs';

const BASE = 'https://x.supabase.co';
globalThis.Deno = { env: { get: (k) => ({ SUPABASE_URL: BASE, SUPABASE_SERVICE_ROLE_KEY: 'svc' })[k] ?? '' }, serve: () => {} };
const TOKEN = 'A'.repeat(43);
const day = new Date(Date.now() + 5 * 86_400_000).toISOString().slice(0, 10);
const post = (id, brand, status, data = {}) => row(id, { origin: 'claude', time: '10:00', format: 'reel', ...data }, { title: id, brand_id: brand, campaign_id: '', status, date: day });
const db = {
  crm_brands: [row('mbrd_001', { name: 'CeroFiao', hashtags: '#CeroFiao', spaceId: 'sp_sch', pillars: 'Tasas\nAhorro', cadence: 3 }, { name: 'CeroFiao' }), row('mbrd_002', { name: 'Lion' }, { name: 'Lion' })],
  crm_campaigns: [row('mcmp_001', { name: 'Lanzamiento', goal: 'Leads' }, { name: 'Lanzamiento', brand_id: 'mbrd_001', status: 'active', start_date: '2026-12-01', end_date: '' })],
  crm_posts: [post('mpst_diseno', 'mbrd_001', 'diseno'), post('mpst_idea1', 'mbrd_001', 'idea'), post('mpst_lion1', 'mbrd_002', 'idea'), post('mpst_mia01', 'mbrd_001', 'idea', { origin: undefined })],
};
const fake = install(db, { negocio_mcp_check: ({ token }) => token === TOKEN });
const { handle, serve } = await import('./index.ts');
const call = async (name, args = {}) => {
  const { result } = await handle({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } });
  return { bad: !!result.isError, text: result.content[0].text };
};
const find = (id) => db.crm_posts.find((x) => x.id === id);
let n = 0;
const it = async (what, fn) => {
  await fn();
  n += 1;
  console.log(`OK  ${what}`);
};

await it('arranca y ofrece sus diez herramientas', async () => {
  const init = await handle({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18' } });
  assert.deepEqual([init.result.serverInfo.name, init.result.protocolVersion], ['schwarck-negocio', '2025-06-18']);
  const { result } = await handle({ jsonrpc: '2.0', id: 2, method: 'tools/list' });
  assert.deepEqual(result.tools.map((t) => t.name), ['ver_negocio', 'ver_calendario', 'ver_publicacion', 'crear_publicaciones', 'editar_publicacion', 'crear_marcas', 'editar_marca', 'borrar_publicacion', 'crear_campanas', 'editar_campana']);
});
await it('ver el negocio, el calendario de una marca y una publicación', async () => {
  const biz = JSON.parse((await call('ver_negocio')).text);
  assert.deepEqual([biz.marcas.length, biz.campanas.length, biz.proximas.length], [2, 1, 4]);
  const lion = await call('ver_calendario', { marca: 'lion' });
  assert.match(lion.text, /^1 publicaciones/);
  assert.match(lion.text, /mpst_lion1/);
  const one = await call('ver_publicacion', { id: 'mpst_idea1' });
  assert.deepEqual([one.bad, JSON.parse(one.text).marca], [false, 'CeroFiao']);
  assert.ok((await call('ver_publicacion', { id: 'mpst_nada1' })).bad);
});
await it('crear: con los datos del escritorio, y todo o nada', async () => {
  const before = db.crm_posts.length;
  const ok = await call('crear_publicaciones', { publicaciones: [{ marca: 'cerofiao', titulo: 'Tasa', fecha: '2026-12-15', formato: 'reel', campana: 'Lanzamiento', estado: 'guion', papel: 'atraccion' }, { marca: 'mbrd_001', titulo: 'Ahorro', fecha: '2026-12-17', hora: '9:30', formato: 'carrusel' }] });
  assert.equal(ok.bad, false, ok.text);
  const [a, b] = db.crm_posts.slice(-2);
  assert.deepEqual([a.status, a.campaign_id, a.data.spaceId, a.data.role, a.data.origin, a.data.time], ['guion', 'mcmp_001', 'sp_sch', 'tof', 'claude', '12:00']);
  assert.deepEqual([b.status, b.data.time, b.data.hashtags], ['idea', '09:30', '#CeroFiao']);
  const bad = await call('crear_publicaciones', { publicaciones: [{ marca: 'CeroFiao', titulo: 'Bien', fecha: '2026-12-18', formato: 'reel' }, { marca: 'Nadie', titulo: 'Mal', fecha: '2026-13-40', formato: 'reel' }] });
  assert.ok(bad.bad && /#2/.test(bad.text));
  assert.equal(db.crm_posts.length, before + 2);
});
await it('editar: solo en idea o guion, y solo lo que viene', async () => {
  const r = await call('editar_publicacion', { id: 'mpst_idea1', cambios: { copy: 'Nuevo' } });
  assert.equal(r.bad, false, r.text);
  assert.deepEqual([find('mpst_idea1').data.copyIg, find('mpst_idea1').title, find('mpst_idea1').data.origin], ['Nuevo', 'mpst_idea1', 'claude']);
  const no = await call('editar_publicacion', { id: 'mpst_diseno', cambios: { titulo: 'X' } });
  assert.ok(no.bad && /escritorio/.test(no.text));
});
await it('borrar: solo las ideas que cargó Claude, con baja suave', async () => {
  assert.equal((await call('borrar_publicacion', { id: 'mpst_lion1' })).bad, false);
  assert.equal(typeof find('mpst_lion1').deleted_at, 'string');
  for (const id of ['mpst_diseno', 'mpst_mia01']) assert.ok((await call('borrar_publicacion', { id })).bad, id);
  assert.equal(find('mpst_mia01').deleted_at, null);
});
await it('marcas: importar sin duplicar y completar una', async () => {
  const r = await call('crear_marcas', { marcas: [{ nombre: 'Física', usuario: 'fisica', colores: { acento: '#F59E0B' }, icono: 'bolt' }, { nombre: 'cerofiao' }] });
  assert.ok(!r.bad && /Ya existían.*cerofiao/.test(r.text), r.text);
  const made = db.crm_brands.at(-1).data;
  assert.deepEqual([db.crm_brands.length, made.handle, made.colors.accent, made.icon], [3, '@fisica', '#f59e0b', 'i:bolt']);
  assert.ok((await call('crear_marcas', { marcas: [{ nombre: 'Rara', colores: { principal: 'rojo' } }] })).bad);
  const e = await call('editar_marca', { marca: 'CeroFiao', cambios: { tono: 'Cercano' } });
  assert.equal(e.bad, false, e.text);
  assert.deepEqual([db.crm_brands[0].data.tone, db.crm_brands[0].data.hashtags, db.crm_brands[1].data.tone], ['Cercano', '#CeroFiao', undefined]);
});
await it('campañas: crear como el escritorio, sin duplicar en la misma marca', async () => {
  const before = db.crm_campaigns.length;
  const r = await call('crear_campanas', { campanas: [
    { nombre: 'Navidad', marca: 'cerofiao', desde: '2026-12-15', hasta: '2026-12-31', tipo: 'clientes_potenciales', enlace: 'https://cerofiao.com/navidad', mensaje_clave: 'Ahorra en diciembre', por_semana: 4, redes: ['Instagram', 'tiktok', 'instagram'], presupuesto: 120.456, leads_esperados: 30 },
    { nombre: 'Verano', marca: 'Lion' },
    { nombre: 'lanzamiento', marca: 'CeroFiao' },
  ] });
  assert.equal(r.bad, false, r.text);
  assert.match(r.text, /Ya existían.*lanzamiento/);
  assert.equal(db.crm_campaigns.length, before + 2);
  const [a, b] = db.crm_campaigns.slice(-2);
  assert.deepEqual([a.name, a.brand_id, a.status, a.start_date, a.end_date], ['Navidad', 'mbrd_001', 'planned', '2026-12-15', '2026-12-31']);
  assert.deepEqual([a.data.objective, a.data.url, a.data.plan, a.data.budget, a.data.spent, a.data.leadsTarget, a.data.currency, a.data.spaceId, a.data.origin], ['leads', 'https://cerofiao.com/navidad', { message: 'Ahorra en diciembre', perWeek: 4, channels: ['instagram', 'tiktok'] }, 120.46, 0, 30, 'USD', 'sp_sch', 'claude']);
  assert.match(a.id, /^mcmp_/);
  assert.equal(a.data.id, a.id);
  // Sin fechas: de hoy a 30 días, y otro color que la anterior.
  assert.equal(b.data.spaceId, undefined);
  assert.equal(Date.parse(`${b.end_date}T12:00:00Z`) - Date.parse(`${b.start_date}T12:00:00Z`), 30 * 86_400_000);
  assert.notEqual(a.data.color, b.data.color);
  // Todo o nada, y nunca terminada.
  const bad = await call('crear_campanas', { campanas: [{ nombre: 'Bien', marca: 'Lion' }, { nombre: 'Mal', marca: 'Lion', desde: '2026-12-20', hasta: '2026-12-01' }, { nombre: 'Rara', marca: 'Lion', estado: 'terminada' }] });
  assert.ok(bad.bad && /#2/.test(bad.text) && /#3/.test(bad.text), bad.text);
  assert.equal(db.crm_campaigns.length, before + 2);
  const biz = JSON.parse((await call('ver_negocio')).text);
  const navidad = biz.campanas.find((c) => c.nombre === 'Navidad');
  assert.deepEqual([navidad.tipo, navidad.mensaje_clave, navidad.por_semana], ['Clientes potenciales', 'Ahorra en diciembre', 4]);
});
await it('campañas: editar solo lo que viene, sin tocar anuncios ni lo gastado', async () => {
  const c = db.crm_campaigns[0];
  c.data.ads = [{ id: 'ad1', name: 'Reel', spent: 40 }];
  c.data.spent = 40;
  c.data.plan = { perWeek: 2, formats: { reel: 3 }, message: 'Antes' };
  const r = await call('editar_campana', { campana: 'Lanzamiento', cambios: { mensaje_clave: 'Ahora', hasta: '2027-01-15', moneda: 'EUR' } });
  assert.equal(r.bad, false, r.text);
  assert.deepEqual([c.end_date, c.data.end, c.data.plan, c.data.ads.length, c.data.spent, c.data.currency, c.data.goal, c.name, c.status], ['2027-01-15', '2027-01-15', { perWeek: 2, formats: { reel: 3 }, message: 'Ahora' }, 1, 40, 'EUR', 'Leads', 'Lanzamiento', 'active']);
  // Otro nombre que ya usa su marca, una fecha al revés o pedir terminarla: no.
  for (const cambios of [{ nombre: 'navidad' }, { hasta: '2026-11-01' }, { estado: 'terminada' }]) assert.ok((await call('editar_campana', { campana: c.id, cambios })).bad, JSON.stringify(cambios));
  assert.equal(c.name, 'Lanzamiento');
  // La que ya terminó, la que no existe y un cambio a la vez que el escritorio: tampoco.
  db.crm_campaigns.at(-1).status = 'done';
  assert.ok(/terminó/.test((await call('editar_campana', { campana: db.crm_campaigns.at(-1).id, cambios: { notas: 'x' } })).text));
  assert.ok((await call('editar_campana', { campana: 'Nadie', cambios: { notas: 'x' } })).bad);
  fake.loseNextPatch = true;
  assert.ok(/mientras/.test((await call('editar_campana', { campana: c.id, cambios: { notas: 'x' } })).text));
});
await it('la dirección: una inventada no entra', async () => {
  const ping = (t) => serve(new Request(`${BASE}/functions/v1/negocio-mcp/${t}`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 9, method: 'ping' }) }));
  assert.deepEqual([(await ping('B'.repeat(43))).status, (await ping(TOKEN)).status], [404, 200]);
});
await it('la guía para otras IA nombra cada herramienta, cada campo y cada valor', async () => {
  const guide = readFileSync(new URL('../../../docs/guia-ia-negocio.md', import.meta.url), 'utf8');
  const says = (word, where) => assert.ok(guide.includes(`\`${word}\``), `la guía no dice «${word}» (${where})`);
  const walk = (schema, where) => {
    for (const [k, v] of Object.entries(schema.properties ?? {})) {
      says(k, where);
      for (const x of v.enum ?? []) says(x, `${where}.${k}`);
      walk(v.items ?? v, `${where}.${k}`);
    }
  };
  const { result } = await handle({ jsonrpc: '2.0', id: 1, method: 'tools/list' });
  for (const t of result.tools) {
    says(t.name, 'herramientas');
    walk(t.inputSchema, t.name);
  }
  const biz = JSON.parse((await call('ver_negocio')).text);
  for (const k of [...Object.keys(biz), ...Object.keys(biz.marcas[0]), ...Object.keys(biz.campanas[0])]) says(k, 'ver_negocio');
  assert.ok(!/nk_[A-Za-z0-9_-]{20}|negocio-mcp\/[A-Za-z0-9_-]{20}/.test(guide), 'la guía no lleva llaves');
});
await it('lo que la guía dice que no avisa: se corta, se sustituye y vuelve a idea', async () => {
  const made = await call('crear_publicaciones', { publicaciones: [{ marca: 'CeroFiao', titulo: 'x'.repeat(200), fecha: '2026-12-19', formato: 'reel', papel: 'fama', categoria: 'Nada', copy: 'y'.repeat(3000) }] });
  assert.equal(made.bad, false, made.text);
  const p = db.crm_posts.at(-1);
  assert.deepEqual([p.title.length, p.data.copyIg.length, p.data.role, p.data.category], [160, 2200, 'tof', 'Producto']);
  await call('editar_publicacion', { id: p.id, cambios: { estado: 'guion' } });
  assert.equal(p.status, 'guion');
  await call('editar_publicacion', { id: p.id, cambios: { estado: 'publicado', campana: 'Lanzamiento' } });
  assert.deepEqual([p.status, p.campaign_id], ['idea', 'mcmp_001']);
  await call('editar_publicacion', { id: p.id, cambios: { campana: '' } });
  assert.equal(p.campaign_id, '');
  assert.match((await call('ver_calendario', { desde: 'ayer', hasta: 'nunca' })).text, /publicaciones del \d{4}/);
});
await it('la llave también vale en la cabecera, y solo se entra con POST', async () => {
  const url = `${BASE}/functions/v1/negocio-mcp`;
  const body = JSON.stringify({ jsonrpc: '2.0', id: 9, method: 'ping' });
  assert.equal((await serve(new Request(url, { method: 'POST', body, headers: { authorization: `Bearer ${TOKEN}` } }))).status, 200);
  assert.equal((await serve(new Request(url, { method: 'POST', body }))).status, 404);
  for (const method of ['GET', 'DELETE']) assert.equal((await serve(new Request(`${url}/${TOKEN}`, { method }))).status, 405);
  const note = JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' });
  assert.equal((await serve(new Request(`${url}/${TOKEN}`, { method: 'POST', body: note }))).status, 202);
});
assert.ok(fake.calls.length > 0);
console.log(`TODO OK: ${n} grupos`);
