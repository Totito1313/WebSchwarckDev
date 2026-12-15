// Prueba de negocio-mcp sin red: `node supabase/functions/negocio-mcp/prueba.mjs`.
// Llama a las herramientas como Claude, con la base de mentira de `_pruebas/postgrest.mjs`.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { install, row, stamp } from '../_pruebas/postgrest.mjs';

const BASE = 'https://x.supabase.co';
globalThis.Deno = { env: { get: (k) => ({ SUPABASE_URL: BASE, SUPABASE_SERVICE_ROLE_KEY: 'svc' })[k] ?? '' }, serve: () => {} };
const TOKEN = 'A'.repeat(43);
const day = new Date(Date.now() + 5 * 86_400_000).toISOString().slice(0, 10);
const post = (id, brand, status, data = {}) => row(id, { origin: 'claude', time: '10:00', format: 'reel', ...data }, { title: id, brand_id: brand, campaign_id: '', status, date: day });
const db = {
  crm_brands: [row('mbrd_001', { name: 'CeroFiao', hashtags: '#CeroFiao', spaceId: 'sp_sch', pillars: 'Tasas\nAhorro', cadence: 3 }, { name: 'CeroFiao' }), row('mbrd_002', { name: 'Lion' }, { name: 'Lion' })],
  crm_campaigns: [row('mcmp_001', { name: 'Lanzamiento', goal: 'Leads' }, { name: 'Lanzamiento', brand_id: 'mbrd_001', status: 'active', start_date: '2026-12-01', end_date: '' })],
  crm_posts: [post('mpst_diseno', 'mbrd_001', 'diseno'), post('mpst_idea1', 'mbrd_001', 'idea'), post('mpst_lion1', 'mbrd_002', 'idea'), post('mpst_mia01', 'mbrd_001', 'idea', { origin: undefined })],
  crm_files: [],
  // Ventas: el negocio, una forma de cobro, Patricio (con datos fiscales para el espacio FFH) y el catálogo.
  crm_settings: [row('default', { name: 'Schwarck', currency: 'USD', dueDays: 30, quoteDays: 10, autoTax: true, taxRate: 16, taxLabel: 'IVA', terms: 'Pago a 30 días.', notes: 'Gracias.', email: 'hola@estudio.test' })],
  crm_paytemplates: [row('mpay_tpl', { name: 'Zelle', method: 'zelle', isDefault: true, fields: [{ label: 'Correo', value: 'pagos@estudio.test' }] })],
  crm_spaces: [{ ...row('sp_ffh', { name: 'FFH', key: 'FFH', customerId: 'mcus_pat' }), key: 'FFH', name: 'FFH' }],
  crm_customers: [row('mcus_pat', { name: 'Patricio', company: 'Grupo P', email: 'patricio@cliente.test', currency: 'USD', billingProfiles: [{ id: 'bp1', label: 'FFH', legalName: 'FFH Holding C.A.', taxId: 'J-123', address: 'Caracas', email: 'fact@ffh.test', spaceId: 'sp_ffh' }] })],
  crm_catalog: [row('mcat_logo', { name: 'Logo', description: 'Logo y manual', price: 120, currency: 'USD', taxed: true, image: '' }), row('mcat_sop', { name: 'Soporte', price: 25, currency: 'USD', unit: 'hora' }), row('mcat_old', { name: 'Viejo', price: 5, archived: true })],
  crm_projects: [row('mprj_web', { name: 'Web FFH', code: 'WEB', spaceId: 'sp_ffh' })],
  crm_leads: [],
  crm_docs: [],
  crm_doc_payments: [],
};
// `crm_sync_push` de mentira (lo que llama `negocio_conector_push`): guarda la fila y numera al emitir.
const series = {};
const PREFIX = { invoice: 'FAC', quote: 'COT', proposal: 'PRO', receipt: 'REC' };
const pushes = [];
function fakePush({ p_ops }) {
  pushes.push(p_ops);
  const results = [];
  for (const op of p_ops) {
    const table = (db[op.table] ??= []);
    const old = table.find((x) => x.id === op.id);
    if (op.op === 'delete') {
      if (old) old.deleted_at = stamp();
      results.push({ table: op.table, id: op.id, op: 'delete', ok: true });
      continue;
    }
    const data = structuredClone(op.row.data);
    const out = { table: op.table, id: op.id, op: 'upsert', ok: true };
    let cols = {};
    if (op.table === 'crm_docs') {
      let num = old?.number || data.number || '';
      if (!num && (data.status || 'draft') !== 'draft') {
        const key = `${PREFIX[data.type]}-${String(data.issueDate || '2026').slice(0, 4)}`;
        series[key] = (series[key] ?? 0) + 1;
        num = `${key}-${String(series[key]).padStart(4, '0')}`;
        data.number = num;
      }
      out.number = num;
      cols = { number: num, type: data.type, status: data.status };
    }
    if (op.table === 'crm_doc_payments') cols = { doc_id: op.row.doc_id };
    if (old) Object.assign(old, cols, { data, deleted_at: null, server_updated_at: stamp() });
    else table.push(row(op.id, data, cols));
    results.push(out);
  }
  return { server_time: stamp(), results };
}
// Las conexiones (llaves `nk_…` de Mi negocio › Conexiones) que conoce la base de mentira.
const KEYS = {
  ['nk_' + 'P'.repeat(43)]: { id: 'k-plan', name: 'Planificador', scopes: ['marcas:leer', 'campanas:leer', 'publicaciones:leer', 'publicaciones:escribir'] },
  ['nk_' + 'T'.repeat(43)]: { id: 'k-todo', name: 'Claude del estudio', scopes: ['marcas:leer', 'marcas:escribir', 'publicaciones:leer', 'publicaciones:escribir', 'publicaciones:publicar', 'archivos:escribir', 'borrar', 'inventado'] },
  ['nk_' + 'L'.repeat(43)]: { id: 'k-lleno', name: 'Lleno', scopes: ['marcas:leer'], limited: true, retry_after: 12 },
};
const fake = install(db, { negocio_mcp_check: ({ token }) => token === TOKEN, negocio_api_check: ({ p_token }) => KEYS[p_token] ?? null, negocio_conector_push: fakePush });
// El almacén de Supabase y la web, de mentira: lo subido queda en `stored`.
const stored = new Map();
const PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 1, 2, 3, 4]);
const MP4 = new Uint8Array(3000).fill(7);
const web = { 'https://cdn.example.com/logo.png': ['image/png', PNG], 'https://cdn.example.com/doc.pdf': ['application/pdf', PNG], 'https://cdn.example.com/page': ['text/html', PNG] };
const fetched = [];
const rest = globalThis.fetch;
globalThis.fetch = async (url, init = {}) => {
  const u = new URL(url);
  const json = (v, status = 200) => new Response(JSON.stringify(v), { status });
  const sp = /^\/storage\/v1\/object\/(sign\/|upload\/sign\/|list\/)?negocio(?:\/(.*))?$/.exec(u.pathname);
  if (u.origin === BASE && sp) {
    const [, op = '', path = ''] = sp;
    const key = decodeURIComponent(path);
    if (op === 'sign/') return json({ signedURL: `/object/sign/negocio/${path}?token=t` });
    if (op === 'upload/sign/' && init.method === 'PUT') return stored.set(key, { type: init.headers?.['content-type'] ?? '', bytes: init.body }), json({ Key: key });
    if (op === 'upload/sign/') return json({ url: `/object/upload/sign/negocio/${path}?token=up` });
    if (op === 'list/') {
      const { prefix, search } = JSON.parse(init.body);
      return json([...stored.entries()].filter(([k]) => k === `${prefix}/${search}`).map(([k, v]) => ({ name: k.split('/').pop(), metadata: { size: v.bytes.length, mimetype: v.type } })));
    }
    if (init.method === 'DELETE') return stored.delete(key), json({});
    return stored.set(key, { type: init.headers['content-type'], bytes: init.body }), json({ Key: key });
  }
  if (u.origin !== BASE) {
    fetched.push(url);
    if (url === 'https://cdn.example.com/r') return new Response(null, { status: 302, headers: { location: '/logo.png' } });
    if (url === 'https://cdn.example.com/huge.mp4') return new Response(MP4, { headers: { 'content-type': 'video/mp4', 'content-length': '60000000' } });
    if (u.hostname === 'drive.usercontent.google.com') return new Response(MP4, { headers: { 'content-type': 'application/octet-stream', 'content-disposition': 'attachment; filename="reel final.mp4"' } });
    const hit = web[url];
    return hit ? new Response(hit[1], { headers: { 'content-type': hit[0] } }) : new Response('no', { status: 404 });
  }
  return rest(url, init);
};
const { handle, serve, STUDIO, SCOPES } = await import('./index.ts');
const PLAN = { id: 'k-plan', name: 'Planificador', scopes: KEYS['nk_' + 'P'.repeat(43)].scopes };
const TODO = { id: 'k-todo', name: 'Claude del estudio', scopes: KEYS['nk_' + 'T'.repeat(43)].scopes.filter((x) => x !== 'inventado') };
const call = async (name, args = {}, conn = STUDIO) => {
  const { result } = await handle({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }, conn);
  return { bad: !!result.isError, text: result.content[0].text };
};
const brand = (id) => db.crm_brands.find((x) => x.id === id);
const fileRow = (path) => db.crm_files.find((x) => x.path === path);
const find = (id) => db.crm_posts.find((x) => x.id === id);
let n = 0;
const it = async (what, fn) => {
  await fn();
  n += 1;
  console.log(`OK  ${what}`);
};

await it('arranca, y cada conexión ve solo las herramientas de sus permisos', async () => {
  const init = await handle({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18' } });
  assert.deepEqual([init.result.serverInfo.name, init.result.protocolVersion], ['schwarck-negocio', '2025-06-18']);
  const names = async (conn) => (await handle({ jsonrpc: '2.0', id: 2, method: 'tools/list' }, conn)).result.tools.map((t) => t.name);
  assert.deepEqual(await names(STUDIO), ['ver_negocio', 'ver_marca', 'ver_calendario', 'ver_publicacion', 'crear_publicaciones', 'editar_publicacion', 'apuntar_resultados', 'crear_marcas', 'editar_marca', 'subir_archivo', 'pedir_subida', 'terminar_subida', 'quitar_archivo', 'borrar_publicacion', 'crear_campanas', 'editar_campana']);
  assert.deepEqual(await names(PLAN), ['ver_negocio', 'ver_marca', 'ver_calendario', 'ver_publicacion', 'crear_publicaciones', 'editar_publicacion', 'subir_archivo', 'pedir_subida', 'terminar_subida', 'quitar_archivo', 'borrar_publicacion']);
  assert.deepEqual(await names({ id: 'x', name: 'Solo marcas', scopes: ['marcas:leer'] }), ['ver_negocio', 'ver_marca']);
  // Lo que no ve, tampoco lo puede llamar; y el estado que ofrece depende de si puede publicar.
  const no = await call('crear_marcas', { marcas: [{ nombre: 'X' }] }, PLAN);
  assert.ok(no.bad && /permiso/.test(no.text), no.text);
  const tools = (await handle({ jsonrpc: '2.0', id: 3, method: 'tools/list' }, PLAN)).result.tools;
  assert.deepEqual(tools.find((t) => t.name === 'editar_publicacion').inputSchema.properties.cambios.properties.estado.enum, ['idea', 'guion']);
  const only = JSON.parse((await call('ver_negocio', {}, { id: 'c', name: 'Campañas', scopes: ['campanas:leer'] })).text);
  assert.deepEqual([only.marcas.length, only.campanas.length > 0, only.proximas.length], [0, true, 0]);
  const all = (await handle({ jsonrpc: '2.0', id: 4, method: 'tools/list' })).result.tools;
  assert.equal(all.find((t) => t.name === 'crear_publicaciones').inputSchema.properties.publicaciones.items.properties.estado.enum.length, 6);
  assert.ok(all.every((t) => !('scopes' in t)));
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
  const no = await call('editar_publicacion', { id: 'mpst_diseno', cambios: { titulo: 'X' } }, PLAN);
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
await it('publicar por indicación: la conexión con permiso cambia cualquier etapa; las demás no', async () => {
  const made = await call('crear_publicaciones', { publicaciones: [{ marca: 'CeroFiao', titulo: 'Lista', fecha: '2026-12-20', formato: 'imagen', estado: 'programado', copy_facebook: 'Para Facebook', enlace: 'https://instagram.com/p/1' }] });
  assert.equal(made.bad, false, made.text);
  const p = db.crm_posts.at(-1);
  assert.deepEqual([p.status, p.data.copyFb, p.data.url], ['programado', 'Para Facebook', 'https://instagram.com/p/1']);
  assert.equal((await call('editar_publicacion', { id: 'mpst_diseno', cambios: { estado: 'aprobado' } })).bad, false);
  assert.equal(find('mpst_diseno').status, 'aprobado');
  assert.ok((await call('editar_publicacion', { id: p.id, cambios: { copy: 'x' } }, PLAN)).bad);
  assert.ok((await call('editar_publicacion', { id: p.id, cambios: { enlace: 'ftp://x' } })).bad);
});
await it('resultados: se suman a los que había y solo con su permiso', async () => {
  const p = find('mpst_diseno');
  p.data.metrics = { reach: 10, likes: 2 };
  const r = await call('apuntar_resultados', { id: 'mpst_diseno', resultados: { alcance: 1500.4, comentarios: 7 }, enlace: 'https://instagram.com/p/2' });
  assert.equal(r.bad, false, r.text);
  assert.deepEqual([p.data.metrics, p.data.url], [{ reach: 1500, likes: 2, comments: 7 }, 'https://instagram.com/p/2']);
  for (const resultados of [{ vistas: 3 }, { alcance: -1 }, {}]) assert.ok((await call('apuntar_resultados', { id: 'mpst_diseno', resultados })).bad, JSON.stringify(resultados));
  assert.ok(/permiso/.test((await call('apuntar_resultados', { id: 'mpst_diseno', resultados: { alcance: 1 } }, PLAN)).text));
});
await it('archivos: el logo desde un enlace, igual que lo guarda el escritorio', async () => {
  const r = await call('subir_archivo', { para: 'logo_marca', marca: 'cerofiao', enlace: 'https://cdn.example.com/r' });
  assert.equal(r.bad, false, r.text);
  const b = brand('mbrd_001');
  assert.match(b.data.logo, /^storage:\/\/negocio\/logos\/\d{4}\/\d{2}\/mfl_[0-9a-f]+_[0-9a-f]+\.png$/);
  const path = b.data.logo.slice('storage://negocio/'.length);
  const f = fileRow(path);
  assert.deepEqual([f.kind, f.owner_table, f.owner_id, f.space_id, f.mime, f.size_bytes, f.bucket, f.name, f.sha256.length], ['logo', 'crm_brands', 'mbrd_001', 'sp_sch', 'image/png', PNG.length, 'negocio', 'logo.png', 64]);
  assert.deepEqual([stored.get(path).type, stored.get(path).bytes.length], ['image/png', PNG.length]);
  const seen = JSON.parse((await call('ver_marca', { marca: 'CeroFiao' })).text);
  assert.match(seen.logo, /^https:\/\/x\.supabase\.co\/storage\/v1\/object\/sign\/negocio\/logos\//);
  assert.deepEqual([seen.pilares, seen.campanas.map((c) => c.nombre)], [['Tasas', 'Ahorro'], ['Navidad', 'Lanzamiento']]);
  const biz = JSON.parse((await call('ver_negocio')).text);
  assert.deepEqual([biz.marcas[0].tiene_logo, biz.esta_conexion.nombre], [true, 'MCP']);
});
await it('archivos: una imagen de la marca en base64, y quitarla sin perderla', async () => {
  const b64 = Buffer.from(PNG).toString('base64');
  const r = await call('subir_archivo', { para: 'recurso_marca', marca: 'Lion', contenido: b64, nombre: 'portada web.png', titulo: 'Portada', nota: 'Para la web' });
  assert.equal(r.bad, false, r.text);
  const b = brand('mbrd_002');
  const [asset] = b.data.assets;
  assert.deepEqual([asset.title, asset.note, asset.darkUrl, asset.id.startsWith('mast_')], ['Portada', 'Para la web', '', true]);
  const path = asset.url.slice('storage://negocio/'.length);
  assert.deepEqual([fileRow(path).kind, fileRow(path).name], ['brand_asset', 'portada web.png']);
  const seen = JSON.parse((await call('ver_marca', { marca: 'lion' })).text);
  assert.equal(seen.imagenes[0].id, asset.id);
  const gone = await call('quitar_archivo', { para: 'recurso_marca', marca: 'Lion', archivo: asset.id });
  assert.equal(gone.bad, false, gone.text);
  assert.deepEqual([b.data.assets.length, typeof fileRow(path).deleted_at, stored.has(path)], [0, 'string', true]);
  assert.ok((await call('quitar_archivo', { para: 'recurso_marca', marca: 'Lion', archivo: asset.id })).bad);
});
await it('archivos: el vídeo de una publicación desde Drive, con su portada', async () => {
  const r = await call('subir_archivo', { para: 'publicacion', publicacion: 'mpst_idea1', enlace: 'https://drive.google.com/file/d/1AbCdEfGhIjK/view?usp=sharing' });
  assert.equal(r.bad, false, r.text);
  assert.ok(fetched.some((u) => u.startsWith('https://drive.usercontent.google.com/download?id=1AbCdEfGhIjK')));
  const p = find('mpst_idea1');
  const [video] = p.data.media;
  assert.deepEqual([video.type, video.name, video.size, p.data.assetUrl], ['video/mp4', 'reel final.mp4', MP4.length, `storage://negocio/${video.path}`]);
  assert.match(video.path, /^photos\//);
  // Una segunda imagen no cambia la portada si no se pide; quitar la portada pasa a la siguiente.
  await call('subir_archivo', { para: 'publicacion', publicacion: 'mpst_idea1', enlace: 'https://cdn.example.com/logo.png', portada: false });
  assert.deepEqual([p.data.media.length, p.data.assetUrl], [2, `storage://negocio/${video.path}`]);
  const seen = JSON.parse((await call('ver_publicacion', { id: 'mpst_idea1' })).text);
  assert.deepEqual([seen.archivos.length, seen.portada.includes('/object/sign/negocio/photos/')], [2, true]);
  await call('quitar_archivo', { para: 'publicacion', publicacion: 'mpst_idea1', archivo: video.id });
  assert.equal(p.data.assetUrl, `storage://negocio/${p.data.media[0].path}`);
});
await it('archivos: lo que no se sube', async () => {
  const before = stored.size;
  const tries = [
    [{ para: 'logo_marca', marca: 'Lion', enlace: 'http://cdn.example.com/logo.png' }, /https/],
    [{ para: 'logo_marca', marca: 'Lion', enlace: 'https://169.254.169.254/latest' }, /https/],
    [{ para: 'logo_marca', marca: 'Lion', enlace: 'https://localhost/logo.png' }, /https/],
    [{ para: 'logo_marca', marca: 'Lion', enlace: 'https://cdn.example.com/page' }, /página/],
    [{ para: 'logo_marca', marca: 'Lion', enlace: 'https://cdn.example.com/doc.pdf' }, /solo van imágenes/],
    [{ para: 'publicacion', publicacion: 'mpst_idea1', enlace: 'https://cdn.example.com/huge.mp4' }, /50 MB/],
    [{ para: 'logo_marca', marca: 'Lion', enlace: 'https://cdn.example.com/logo.png', contenido: 'AAAA', nombre: 'a.png' }, /una sola manera/],
    [{ para: 'logo_marca', marca: 'Lion', contenido: 'AAAA' }, /nombre/],
    [{ para: 'logo_marca', marca: 'Nadie', enlace: 'https://cdn.example.com/logo.png' }, /marca/],
    [{ para: 'biblioteca', enlace: 'https://cdn.example.com/logo.png' }, /permiso/],
  ];
  for (const [args, why] of tries) {
    const r = await call('subir_archivo', args);
    assert.ok(r.bad && why.test(r.text), `${JSON.stringify(args)} → ${r.text}`);
  }
  assert.ok(!fetched.some((u) => u.includes('169.254') || u.includes('localhost')));
  assert.equal(stored.size, before);
  // A la biblioteca, con su permiso.
  assert.equal((await call('subir_archivo', { para: 'biblioteca', enlace: 'https://cdn.example.com/doc.pdf' }, TODO)).bad, false);
  assert.deepEqual([db.crm_files.at(-1).kind, db.crm_files.at(-1).owner_table, db.crm_files.at(-1).meta.originName], ['attachment', null, 'Claude del estudio']);
});
await it('archivos: la subida en dos pasos, solo para quien la pidió', async () => {
  const asked = await call('pedir_subida', { para: 'publicacion', publicacion: 'mpst_idea1', nombre: 'Carrusel 1.jpg', portada: true });
  assert.equal(asked.bad, false, asked.text);
  const up = JSON.parse(asked.text);
  assert.deepEqual([up.metodo, up.cabeceras['content-type']], ['PUT', 'image/jpeg']);
  assert.match(up.url, /^https:\/\/x\.supabase\.co\/storage\/v1\/object\/upload\/sign\/negocio\/photos\/.*\.jpg\?token=up$/);
  assert.ok(/Todavía no/.test((await call('terminar_subida', { subida: up.subida })).text));
  await fetch(up.url, { method: 'PUT', headers: { 'content-type': 'image/jpeg' }, body: PNG });
  assert.ok(/otra conexión/.test((await call('terminar_subida', { subida: up.subida }, TODO)).text));
  const [body, sig] = up.subida.split('.');
  assert.ok(/no vale/.test((await call('terminar_subida', { subida: `${body}x.${sig}` })).text));
  const done = await call('terminar_subida', { subida: up.subida });
  assert.equal(done.bad, false, done.text);
  const p = find('mpst_idea1');
  assert.equal(p.data.assetUrl, `storage://negocio/${p.data.media.at(-1).path}`);
  assert.equal(p.data.media.at(-1).name, 'Carrusel 1.jpg');
  assert.ok(/ya se terminó/.test((await call('terminar_subida', { subida: up.subida })).text));
  assert.ok((await call('pedir_subida', { para: 'logo_marca', marca: 'Lion', nombre: 'logo.exe' })).bad);
});
await it('borrar por indicación: con su permiso y confirmado', async () => {
  const no = await call('borrar_publicacion', { id: 'mpst_mia01' }, TODO);
  assert.ok(no.bad && /confirmado/.test(no.text), no.text);
  assert.equal(find('mpst_mia01').deleted_at, null);
  assert.equal((await call('borrar_publicacion', { id: 'mpst_mia01', confirmado: true }, TODO)).bad, false);
  assert.equal(typeof find('mpst_mia01').deleted_at, 'string');
});
await it('las conexiones con llave: entran, y la que pasó de su límite espera', async () => {
  const url = `${BASE}/functions/v1/negocio-mcp`;
  const ask = (token, body) => serve(new Request(`${url}/${token}`, { method: 'POST', body: JSON.stringify(body) }));
  const list = await ask('nk_' + 'P'.repeat(43), { jsonrpc: '2.0', id: 1, method: 'tools/list' });
  assert.equal(list.status, 200);
  assert.equal((await list.json()).result.tools.length, 11);
  const biz = await ask('nk_' + 'T'.repeat(43), { jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'ver_negocio', arguments: {} } });
  const conn = JSON.parse((await biz.json()).result.content[0].text).esta_conexion;
  assert.deepEqual([conn.nombre, conn.permisos.includes('inventado'), conn.permisos.includes('borrar')], ['Claude del estudio', false, true]);
  assert.equal((await ask('nk_' + 'L'.repeat(43), { jsonrpc: '2.0', id: 3, method: 'ping' })).status, 429);
  assert.equal((await ask('nk_' + 'Z'.repeat(43), { jsonrpc: '2.0', id: 4, method: 'ping' })).status, 404);
});
await it('los permisos son los mismos que admite la base', async () => {
  const sql = readFileSync(new URL('../../migrations/20261214120000_negocio_conexiones_permisos.sql', import.meta.url), 'utf8');
  const listed = [...sql.slice(sql.indexOf('array[')).matchAll(/'([a-z]+(?::[a-z]+)?)'/g)].map((m) => m[1]);
  assert.deepEqual([...listed].sort(), [...SCOPES].sort());
});
await it('la dirección: una inventada no entra', async () => {
  const ping = (t) => serve(new Request(`${BASE}/functions/v1/negocio-mcp/${t}`, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 9, method: 'ping' }) }));
  assert.deepEqual([(await ping('B'.repeat(43))).status, (await ping(TOKEN)).status], [404, 200]);
});
// ── Ventas ──
const VENTAS = { id: 'k-ventas', name: 'Ventas', scopes: ['clientes:leer', 'clientes:escribir', 'leads:leer', 'leads:escribir', 'catalogo:leer', 'catalogo:escribir', 'documentos:leer', 'documentos:escribir', 'documentos:emitir', 'cobros:escribir', 'marcas:leer', 'borrar'] };
const sell = (name, args = {}, conn = VENTAS) => call(name, args, conn);
const docRow = (id) => db.crm_docs.find((x) => x.id === id);
await it('ventas: los cálculos son los mismos que los del escritorio y el teléfono', async () => {
  const { docTotals, docStatus } = await import('./ventas.ts');
  const fx = JSON.parse(readFileSync(new URL('../../../shared/domain-fixtures/finance.json', import.meta.url), 'utf8'));
  for (const c of fx.docTotals) assert.deepEqual(docTotals(c.doc), c.expected, c.name);
  const plain = fx.docStatus.filter((c) => !c.pub);
  assert.ok(plain.length >= 5);
  for (const c of plain) assert.equal(docStatus(c.doc, c.today), c.expected, c.name);
});
await it('ventas: cada conexión ve solo lo suyo', async () => {
  const names = async (conn) => (await handle({ jsonrpc: '2.0', id: 2, method: 'tools/list' }, conn)).result.tools.map((t) => t.name);
  assert.ok(!(await names(STUDIO)).includes('ver_clientes'));
  const read = await names({ id: 'r', name: 'Leer', scopes: ['clientes:leer', 'documentos:leer'] });
  assert.deepEqual(read, ['ver_negocio', 'ver_clientes', 'ver_cliente', 'ver_documentos', 'ver_documento'].filter((n) => n !== 'ver_negocio'));
  assert.ok((await names(VENTAS)).includes('apuntar_cobro') && (await names(VENTAS)).includes('borrar'));
  assert.ok(/permiso/.test((await sell('crear_clientes', { clientes: [{ nombre: 'X' }] }, { id: 'r', name: 'Leer', scopes: ['clientes:leer'] })).text));
});
await it('ventas: clientes sin repetir, buscar y corregir', async () => {
  const made = await sell('crear_clientes', { clientes: [{ nombre: 'Ana Ruiz', empresa: 'Café Aroma', correo: 'Ana@Aroma.test', telefono: '+58 412', moneda: 'VES' }, { nombre: 'Otro', correo: 'patricio@cliente.test' }, { nombre: 'Ana dos', correo: 'ana@aroma.test' }] });
  assert.equal(made.bad, false, made.text);
  assert.match(made.text, /Creados 1 clientes[\s\S]*Ya existían.*Otro.*Ana dos/);
  const ana = db.crm_customers.at(-1).data;
  assert.deepEqual([ana.email, ana.currency, ana.company, ana.taxId, ana.id.startsWith('mcus_')], ['ana@aroma.test', 'VES', 'Café Aroma', '', true]);
  assert.match((await sell('ver_clientes', { buscar: 'aroma' })).text, /^1 clientes:\nAna Ruiz · Café Aroma/);
  assert.ok((await sell('crear_clientes', { clientes: [{ nombre: 'Mal', correo: 'no-es-correo' }] })).bad);
  const ed = await sell('editar_cliente', { cliente: 'ana@aroma.test', cambios: { rif: 'V-1', direccion: 'Valencia' } });
  assert.equal(ed.bad, false, ed.text);
  assert.deepEqual([db.crm_customers.at(-1).data.taxId, db.crm_customers.at(-1).data.name], ['V-1', 'Ana Ruiz']);
  assert.ok(/otro cliente/.test((await sell('editar_cliente', { cliente: 'Ana Ruiz', cambios: { correo: 'patricio@cliente.test' } })).text));
});
await it('ventas: leads con su historial, perderlo pide motivo y pasarlo a cliente', async () => {
  const made = await sell('crear_leads', { leads: [{ nombre: 'Luis', empresa: 'Gym Lion', correo: 'luis@lion.test', fuente: 'instagram', valor: 300, marca: 'Lion', proximo_paso: '2026-12-20' }, { empresa: 'Sin nombre SA' }] });
  assert.equal(made.bad, false, made.text);
  const [luis, sa] = db.crm_leads.slice(-2).map((r) => r.data);
  assert.deepEqual([luis.stage, luis.source, luis.brandId, luis.nextAt, luis.createdOn.length, luis.origin, sa.name, sa.company], ['new', 'instagram', 'mbrd_002', '2026-12-20', 10, 'claude', '', 'Sin nombre SA']);
  assert.ok((await sell('crear_leads', { leads: [{ telefono: '1' }] })).bad);
  await sell('crear_leads', { leads: [{ nombre: 'Ya ganado', etapa: 'won' }] });
  const born = db.crm_leads.at(-1).data;
  assert.deepEqual([born.stage, !!born.wonAt, born.activities.length], ['won', true, 0]);
  assert.ok(/motivo/.test((await sell('crear_leads', { leads: [{ nombre: 'Sin motivo', etapa: 'lost' }] })).text));
  assert.ok(/motivo/.test((await sell('editar_lead', { lead: 'luis@lion.test', cambios: { etapa: 'lost' } })).text));
  await sell('editar_lead', { lead: 'Luis', cambios: { etapa: 'qualified' } });
  await sell('editar_lead', { lead: 'Luis', cambios: { etapa: 'won' } });
  await sell('anotar_lead', { lead: 'Luis', tipo: 'call', texto: 'Quiere empezar en enero' });
  const l = db.crm_leads.find((r) => r.id === luis.id).data;
  assert.deepEqual([l.stage, !!l.wonAt, l.nextAt, l.probability], ['won', true, null, null]);
  assert.deepEqual(l.activities.map((a) => [a.type, a.text]), [['call', 'Quiere empezar en enero'], ['stage', 'Calificado → Ganado'], ['stage', 'Nuevo → Calificado']]);
  const conv = await sell('lead_a_cliente', { lead: 'Luis' });
  assert.equal(conv.bad, false, conv.text);
  const c = db.crm_customers.at(-1).data;
  assert.deepEqual([c.name, c.company, c.email, c.leadId], ['Luis', 'Gym Lion', 'luis@lion.test', luis.id]);
  assert.match(c.notes, /^Llegó como lead por Instagram el/);
  assert.equal(db.crm_leads.find((r) => r.id === luis.id).data.customerId, c.id);
  assert.match((await sell('lead_a_cliente', { lead: 'Luis' })).text, /Ya era cliente/);
  assert.ok(/permiso/.test((await sell('lead_a_cliente', { lead: 'Luis' }, { id: 'l', name: 'Leads', scopes: ['leads:escribir'] })).text));
});
await it('ventas: el catálogo sin repetir, sin los archivados y con su foto', async () => {
  const made = await sell('crear_servicios', { servicios: [{ nombre: 'Página web', precio: 600, categoria: 'Desarrollo', unidad: 'fijo', con_impuesto: true }, { nombre: 'logo' }] });
  assert.equal(made.bad, false, made.text);
  assert.match(made.text, /Ya existían.*logo/);
  const web = db.crm_catalog.at(-1).data;
  assert.deepEqual([web.unit, web.taxed, web.currency, web.image], ['', true, 'USD', '']);
  assert.ok((await sell('crear_servicios', { servicios: [{ nombre: 'Mal', precio: -1 }] })).bad);
  const list = (await sell('ver_catalogo')).text;
  assert.ok(list.includes('Soporte · 25,00 USD / hora') && !list.includes('Viejo'));
  assert.ok((await sell('ver_catalogo', { archivados: true })).text.includes('Viejo'));
  await sell('editar_servicio', { servicio: 'Soporte', cambios: { precio: 30, unidad: 'sesion' } });
  assert.deepEqual([db.crm_catalog[1].data.price, db.crm_catalog[1].data.unit], [30, 'sesion']);
  const photo = await sell('subir_archivo', { para: 'servicio', servicio: 'Logo', enlace: 'https://cdn.example.com/logo.png' });
  assert.equal(photo.bad, false, photo.text);
  assert.match(db.crm_catalog[0].data.image, /^storage:\/\/negocio\/photos\//);
  assert.equal((await sell('quitar_archivo', { para: 'servicio', servicio: 'Logo' })).bad, false);
  assert.equal(db.crm_catalog[0].data.image, '');
});
await it('ventas: una factura como las apps, con los datos fiscales del espacio', async () => {
  const r = await sell('crear_documento', { tipo: 'factura', cliente: 'patricio@cliente.test', espacio: 'FFH', lineas: [{ servicio: 'Logo' }, { concepto: 'Horas extra', cantidad: 2, precio: 50 }], descuento: { tipo: 'porcentaje', valor: 10 }, retencion: { tasa: 75, sobre: 'impuesto' } });
  assert.equal(r.bad, false, r.text);
  const d = db.crm_docs.at(-1).data;
  assert.deepEqual([d.type, d.status, d.number, d.currency, d.spaceId, d.dueDate, d.payment.name, d.sections[0].body, d.from.name], ['invoice', 'draft', '', 'USD', 'sp_ffh', d.issueDate && new Date(Date.parse(`${d.issueDate}T12:00:00Z`) + 30 * 864e5).toISOString().slice(0, 10), 'Zelle', 'Pago a 30 días.', 'Schwarck']);
  assert.deepEqual([d.customer.name, d.customer.company, d.customer.taxId, d.customer.email], ['Patricio', 'FFH Holding C.A.', 'J-123', 'fact@ffh.test']);
  assert.deepEqual([d.items[0].catalogId, d.items[0].price, d.items[1].qty, d.tax], ['mcat_logo', 120, 2, { label: 'IVA', rate: 16 }]);
  const seen = JSON.parse((await sell('ver_documento', { documento: d.id })).text);
  // 220 de líneas, 22 de descuento, 198 de base, 31,68 de IVA y 23,76 de retención (75 % del IVA).
  assert.deepEqual(seen.totales, { subtotal: 220, descuento: 22, base: 198, impuesto: 31.68, retencion: 23.76, envio: 0, total: 205.92, cobrado: 0, pendiente: 205.92 });
  // Una cotización sin impuesto y en otra moneda; una propuesta con título.
  assert.equal((await sell('crear_documento', { tipo: 'cotizacion', cliente: 'Ana Ruiz', lineas: [{ concepto: 'Menú', precio: 1000 }], sin_impuesto: true })).bad, false);
  const q = db.crm_docs.at(-1).data;
  assert.deepEqual([q.type, q.currency, q.tax, q.validUntil.length], ['quote', 'VES', null, 10]);
  for (const bad of [{ tipo: 'factura', lineas: [{ concepto: 'x' }] }, { tipo: 'factura', cliente: 'Patricio' }, { tipo: 'factura', cliente: 'Nadie', lineas: [{ concepto: 'x' }] }, { tipo: 'factura', cliente: 'Patricio', lineas: [{ precio: 5 }] }, { tipo: 'factura', cliente: 'Patricio', lineas: [{ concepto: 'x', cantidad: 0 }] }, { tipo: 'factura', cliente: 'Patricio', lineas: [{ concepto: 'x' }], descuento: { tipo: 'porcentaje', valor: 150 } }]) {
    assert.ok((await sell('crear_documento', bad)).bad, JSON.stringify(bad));
  }
});
await it('ventas: editar el borrador, emitir con el número de Supabase y no tocarlo después', async () => {
  const inv = db.crm_docs.find((x) => x.data.type === 'invoice');
  const ed = await sell('editar_documento', { documento: inv.id, cambios: { notas: 'Gracias, Patricio.', envio: 10 } });
  assert.equal(ed.bad, false, ed.text);
  assert.deepEqual([inv.data.notes, inv.data.shipping, inv.data.items.length], ['Gracias, Patricio.', { amount: 10 }, 2]);
  const no = await sell('emitir_documento', { documento: inv.id }, { id: 'x', name: 'Sin emitir', scopes: ['documentos:escribir'] });
  assert.ok(no.bad && /permiso/.test(no.text));
  const em = await sell('emitir_documento', { documento: inv.id });
  assert.equal(em.bad, false, em.text);
  assert.match(em.text, /FAC-2026-0001/);
  assert.deepEqual([inv.number, inv.data.status, inv.data.number], ['FAC-2026-0001', 'sent', 'FAC-2026-0001']);
  assert.ok(/no se cambia/.test((await sell('editar_documento', { documento: 'FAC-2026-0001', cambios: { notas: 'x' } })).text));
  assert.ok(/ya está emitido/.test((await sell('emitir_documento', { documento: 'fac-2026-0001' })).text));
  assert.match((await sell('ver_documentos', { tipo: 'factura' })).text, /FAC-2026-0001 · Factura · FFH Holding C\.A\. · .* · 215,92 USD · pendiente 215,92 USD · pendiente/);
});
await it('ventas: cobros como «Registrar pago», con su recibo y su historial', async () => {
  const inv = db.crm_docs.find((x) => x.number === 'FAC-2026-0001');
  const draft = db.crm_docs.find((x) => x.data.type === 'quote');
  assert.ok(/Los cobros se apuntan en las facturas/.test((await sell('apuntar_cobro', { documento: draft.id, importe: 5 })).text));
  const r = await sell('apuntar_cobro', { documento: 'FAC-2026-0001', importe: 100, forma: 'Zelle', nota: 'Ref 123', recibo: true, fecha: '2026-12-14' });
  assert.equal(r.bad, false, r.text);
  assert.match(r.text, /Queda pendiente 115,92 USD\. Recibo REC-2026-0001/);
  const [pay] = inv.data.payments;
  assert.deepEqual([pay.amount, pay.method, pay.note, pay.date, inv.data.status], [100, 'Zelle', 'Ref 123', '2026-12-14', 'sent']);
  const rec = db.crm_docs.find((x) => x.id === pay.receiptId);
  assert.deepEqual([rec.number, rec.data.type, rec.data.invoiceId, rec.data.balanceAfter, rec.data.items[0].name], ['REC-2026-0001', 'receipt', inv.id, 115.92, 'Pago de la factura FAC-2026-0001']);
  assert.deepEqual([db.crm_doc_payments.at(-1).doc_id, db.crm_doc_payments.at(-1).data.amount], [inv.id, 100]);
  assert.ok(/confirmado/.test((await sell('apuntar_cobro', { documento: 'FAC-2026-0001', importe: 500 })).text));
  assert.equal((await sell('apuntar_cobro', { documento: 'FAC-2026-0001', importe: 115.92 })).bad, false);
  assert.match((await sell('ver_documentos', { estado: 'paid' })).text, /FAC-2026-0001/);
  assert.ok(/ya está pagada/.test((await sell('apuntar_cobro', { documento: 'FAC-2026-0001', importe: 1 })).text));
  // El mismo cobro otra vez (una petición repetida) no se apunta sin confirmar.
  await sell('crear_documento', { tipo: 'factura', cliente: 'Patricio', lineas: [{ concepto: 'Mantenimiento', precio: 50 }], sin_impuesto: true });
  const twice = db.crm_docs.at(-1);
  await sell('emitir_documento', { documento: twice.id });
  assert.equal((await sell('apuntar_cobro', { documento: twice.id, importe: 20, nota: 'Ref 9', fecha: '2026-12-15' })).bad, false);
  assert.ok(/cobro igual/.test((await sell('apuntar_cobro', { documento: twice.id, importe: 20, nota: 'Ref 9', fecha: '2026-12-15' })).text));
  assert.equal((await sell('apuntar_cobro', { documento: twice.id, importe: 20, nota: 'Ref 9', fecha: '2026-12-15', confirmado: true })).bad, false);
  assert.equal(twice.data.payments.length, 2);
  // Una factura en bolívares pide la tasa del día.
  await sell('crear_documento', { tipo: 'factura', cliente: 'Ana Ruiz', lineas: [{ concepto: 'Menú', precio: 3650 }], sin_impuesto: true });
  const ves = db.crm_docs.at(-1);
  await sell('emitir_documento', { documento: ves.id });
  assert.ok(/tasa del día/.test((await sell('apuntar_cobro', { documento: ves.id, importe: 3650 })).text));
  assert.equal((await sell('apuntar_cobro', { documento: ves.id, importe: 3650, tasa: 36.5, fuente_tasa: 'BCV' })).bad, false);
  assert.deepEqual([ves.data.payments[0].rate, ves.data.payments[0].rateBase, ves.data.payments[0].rateSource], [36.5, 'USD', 'BCV']);
});
await it('ventas: ver un cliente con lo facturado y borrar solo lo que se puede', async () => {
  const pat = JSON.parse((await sell('ver_cliente', { cliente: 'Patricio' })).text);
  assert.deepEqual([pat.datos_fiscales_por_empresa[0].razon_social, pat.facturas_por_moneda.USD], ['FFH Holding C.A.', { facturado: 265.92, cobrado: 255.92, pendiente: 10 }]);
  const noDocs = JSON.parse((await sell('ver_cliente', { cliente: 'Patricio' }, { id: 'c', name: 'Clientes', scopes: ['clientes:leer'] })).text);
  assert.equal(noDocs.documentos, undefined);
  assert.ok(/confirmado/.test((await sell('borrar', { tipo: 'lead', id: db.crm_leads.at(-1).id, confirmado: false })).text));
  assert.ok(/tiene 3 documentos/.test((await sell('borrar', { tipo: 'cliente', id: 'mcus_pat', confirmado: true })).text));
  assert.ok(/ya está emitido/.test((await sell('borrar', { tipo: 'documento', id: 'FAC-2026-0001', confirmado: true })).text));
  const q = db.crm_docs.find((x) => x.data.type === 'quote');
  assert.equal((await sell('borrar', { tipo: 'documento', id: q.id, confirmado: true })).bad, false);
  assert.equal(typeof q.deleted_at, 'string');
  const lead = db.crm_leads.at(-1);
  assert.equal((await sell('borrar', { tipo: 'lead', id: lead.id, confirmado: true })).bad, false);
  assert.equal(typeof lead.deleted_at, 'string');
  assert.ok(/permiso/.test((await sell('borrar', { tipo: 'servicio', id: 'mcat_old', confirmado: true }, { id: 'b', name: 'Solo borrar', scopes: ['borrar'] })).text));
  // Todo pasó por `negocio_conector_push`, como las apps.
  assert.ok(pushes.length >= 15 && pushes.every((ops) => ops.length <= 100));
});
await it('ventas: con más de mil fichas, las ve todas', async () => {
  const before = db.crm_customers.length;
  for (let i = 0; i < 1500; i++) db.crm_customers.push(row(`mcus_bulk_${String(i).padStart(5, '0')}`, { name: `Cliente ${i}`, email: `c${i}@bulk.test` }));
  const dup = await sell('crear_clientes', { clientes: [{ nombre: 'Repetido', correo: 'c1499@bulk.test' }] });
  assert.match(dup.text, /Ya existían.*Repetido/);
  assert.equal(db.crm_customers.length, before + 1500);
  db.crm_customers.splice(before);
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
  // Todas las herramientas, también las que solo ve una conexión con todos los permisos.
  const { result } = await handle({ jsonrpc: '2.0', id: 1, method: 'tools/list' }, { id: 'todo', name: 'Todo', scopes: SCOPES });
  for (const t of result.tools) {
    says(t.name, 'herramientas');
    walk(t.inputSchema, t.name);
  }
  const biz = JSON.parse((await call('ver_negocio')).text);
  for (const k of [...Object.keys(biz), ...Object.keys(biz.marcas[0]), ...Object.keys(biz.campanas[0])]) says(k, 'ver_negocio');
  assert.ok(!/nk_[A-Za-z0-9_-]{20}|negocio-mcp\/[A-Za-z0-9_-]{20}/.test(guide), 'la guía no lleva llaves');
});
await it('lo que la guía dice que no avisa: se corta, se sustituye y vuelve a idea', async () => {
  const made = await call('crear_publicaciones', { publicaciones: [{ marca: 'CeroFiao', titulo: 'x'.repeat(200), fecha: '2026-12-19', formato: 'reel', papel: 'fama', categoria: 'Nada', copy: 'y'.repeat(3000) }] }, PLAN);
  assert.equal(made.bad, false, made.text);
  const p = db.crm_posts.at(-1);
  assert.deepEqual([p.title.length, p.data.copyIg.length, p.data.role, p.data.category], [160, 2200, 'tof', 'Producto']);
  await call('editar_publicacion', { id: p.id, cambios: { estado: 'guion' } }, PLAN);
  assert.equal(p.status, 'guion');
  await call('editar_publicacion', { id: p.id, cambios: { estado: 'publicado', campana: 'Lanzamiento' } }, PLAN);
  assert.deepEqual([p.status, p.campaign_id, p.data.originName], ['idea', 'mcmp_001', 'Planificador']);
  await call('editar_publicacion', { id: p.id, cambios: { campana: '' } }, PLAN);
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
