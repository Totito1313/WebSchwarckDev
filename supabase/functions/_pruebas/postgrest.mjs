// Un PostgREST de mentira para probar las funciones sin red, fiel en lo que importa:
//
// - En un filtro sencillo (`id=eq.abc`) el valor se toma TAL CUAL: si lleva comillas, son parte de
//   él y no encuentra nada (comprobado contra la base real el 2026-12-11; una versión anterior de
//   esta prueba las quitaba y escondió el fallo).
// - Dentro de `in.(…)` y de `or=(…)` las comillas sí envuelven el valor.
// - `on_conflict` con `ignore-duplicates`, `order`, `limit`, y la marca de tiempo al editar.

const unq = (v) => (/^".*"$/s.test(v) ? v.slice(1, -1).replaceAll('\\"', '"').replaceAll('\\\\', '\\') : v);
const cmp = { eq: (x, y) => x === y, neq: (x, y) => x !== y, gt: (x, y) => x > y, gte: (x, y) => x >= y, lt: (x, y) => x < y, lte: (x, y) => x <= y };

function top(r, k, cond) {
  const m = /^(eq|neq|gt|gte|lt|lte|is|in|like)\.(.*)$/s.exec(cond);
  if (!m) throw new Error(`filtro sin entender: ${k}=${cond}`);
  const [, op, v] = m;
  if (op === 'is') return v === 'null' ? r[k] === null || r[k] === undefined : String(r[k]) === v;
  if (typeof r[k] === 'boolean') return cmp[op](String(r[k]), v);
  if (op === 'in') return (v.slice(1, -1).match(/"(?:[^"\\]|\\.)*"|[^,]+/g) ?? []).map(unq).includes(r[k]);
  if (op === 'like') return new RegExp(`^${v.replace(/[.+?^${}()|[\]\\]/g, '\\$&').replaceAll('*', '.*')}$`).test(String(r[k] ?? ''));
  return cmp[op](r[k], v);
}

/** `or=(a.gt.x,and(a.eq.x,b.gt.y))`, con los valores entre comillas. */
function logic(text) {
  let i = 0;
  const value = () => {
    const m = /^"(?:[^"\\]|\\.)*"|^[^,()]*/.exec(text.slice(i));
    i += m[0].length;
    return unq(m[0]);
  };
  const group = (all) => {
    i += 1;
    const tests = [];
    while (text[i] !== ')') {
      if (text[i] === ',') i += 1;
      const g = /^(and|or)\(/.exec(text.slice(i));
      if (g) {
        i += g[1].length;
        tests.push(group(g[1] === 'and'));
        continue;
      }
      const [head, col, op] = /^([a-z_]+)\.([a-z]+)\./.exec(text.slice(i));
      i += head.length;
      const v = value();
      tests.push((r) => cmp[op](r[col], v));
    }
    i += 1;
    return (r) => (all ? tests.every((t) => t(r)) : tests.some((t) => t(r)));
  };
  return group(false);
}

let clock = 0;
export const stamp = () => `2026-12-11T10:00:00.${String(++clock).padStart(6, '0')}+00:00`;
export const row = (id, data, cols = {}) => ({ id, data, ...cols, created_at: stamp(), server_updated_at: stamp(), deleted_at: null });

/** Sustituye `fetch`. `db`: las tablas; `rpc`: las funciones. Devuelve lo que se le pidió (`calls`). */
export function install(db, rpc) {
  const state = { calls: [], loseNextPatch: false };
  globalThis.fetch = async (url, init = {}) => {
    const u = new URL(url);
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : undefined;
    state.calls.push({ method, path: u.pathname, body });
    const json = (v, status = 200) => new Response(JSON.stringify(v), { status });
    const fn = /^\/rest\/v1\/rpc\/(.+)$/.exec(u.pathname)?.[1];
    if (fn) return fn in rpc ? json(rpc[fn](body)) : json({ message: `sin función ${fn}` }, 404);
    const table = db[u.pathname.replace('/rest/v1/', '')];
    if (!table) return json({ message: 'sin tabla' }, 404);
    let rows = table;
    let order = [];
    let limit = Infinity;
    for (const [k, v] of u.searchParams) {
      if (k === 'select' || k === 'on_conflict') continue;
      if (k === 'order') order = v.split(',').map((x) => x.split('.'));
      else if (k === 'limit') limit = Number(v);
      else if (k === 'or') rows = rows.filter(logic(v));
      else rows = rows.filter((r) => top(r, k, v));
    }
    if (method === 'POST') {
      const ignore = String(init.headers?.prefer ?? '').includes('ignore-duplicates');
      if (!ignore && body.some((b) => b.id !== undefined && table.some((r) => r.id === b.id))) return json({ message: 'duplicado' }, 409);
      const made = body.filter((b) => b.id === undefined || !table.some((r) => r.id === b.id)).map((b) => ({ id: crypto.randomUUID(), ...b, created_at: stamp(), server_updated_at: stamp(), deleted_at: null }));
      table.push(...made);
      return json(made, 201);
    }
    if (method === 'PATCH') {
      if (state.loseNextPatch) {
        state.loseNextPatch = false;
        return json([]);
      }
      for (const r of rows) Object.assign(r, body, { server_updated_at: stamp() });
      return json(rows);
    }
    rows = [...rows].sort((a, b) => {
      for (const [k, dir] of order) if (a[k] !== b[k]) return (a[k] < b[k] ? -1 : 1) * (dir === 'desc' ? -1 : 1);
      return 0;
    });
    return json(rows.slice(0, limit));
  };
  return state;
}
