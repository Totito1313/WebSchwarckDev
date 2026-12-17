// Pruebas del calendario de la empresa y del resumen de la mañana (`src/lib/agenda-negocio.ts`).
//
//   node --experimental-strip-types --no-warnings mobile/scripts/prueba-calendario.mjs

import assert from "node:assert/strict";
import { register } from "node:module";

register(
  "data:text/javascript," +
    encodeURIComponent(
      'export async function resolve(s, c, next) { try { return await next(s, c); } catch (e) { if (s.startsWith(".") && !s.endsWith(".ts")) return next(s + ".ts", c); throw e; } }',
    ),
);
const { businessEvents, daySummaries } = await import("../src/lib/agenda-negocio.ts");

const iso = (n) => {
  const d = new Date();
  d.setDate(d.getDate() + n);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
const invoice = (id, due, more = {}) => ({ id, type: "invoice", status: "sent", number: `FAC-${id}`, dueDate: due, currency: "USD", customer: { company: "Café Aroma" }, items: [{ name: "Diseño", qty: 1, price: 100 }], payments: [], ...more });
const data = (more = {}) => ({ settings: { currency: "USD" }, customers: [], docs: [], tasks: [], leads: [], projects: [], posts: [], campaigns: [], brands: [], ...more });

// Solo cuenta lo que sigue pendiente.
const ev = businessEvents(
  data({
    docs: [invoice("a", iso(1)), invoice("b", iso(1), { status: "draft" }), invoice("c", iso(1), { payments: [{ id: "p", amount: 100, date: iso(0) }] })],
    tasks: [{ id: "t1", title: "Diseñar", status: "todo", dueDate: iso(0) }, { id: "t2", title: "Hecha", status: "done", dueDate: iso(0) }],
    leads: [{ id: "l1", name: "Luis", stage: "new", nextAt: iso(2) }, { id: "l2", name: "Ana", stage: "won", nextAt: iso(2) }],
    projects: [{ id: "p1", name: "Web", status: "active", dueDate: iso(3) }, { id: "p2", name: "Vieja", status: "completed", dueDate: iso(3) }],
    posts: [{ id: "q1", title: "Reel", date: iso(1), time: "18:30" }],
    campaigns: [{ id: "k1", name: "Navidad", start: iso(0), end: iso(4) }],
  }),
);
assert.deepEqual(ev.map((e) => e.refId).sort(), ["a", "k1", "l1", "p1", "q1", "t1"]);
const reel = ev.find((e) => e.refId === "q1");
assert.equal(reel.allDay, undefined);
assert.equal(reel.start.getHours() * 60 + reel.start.getMinutes(), 18 * 60 + 30);
assert.equal((ev.find((e) => e.refId === "k1").end - ev.find((e) => e.refId === "k1").start) / 86_400_000 >= 4.9, true);
assert.equal(ev.find((e) => e.refId === "t1").readOnly, false, "una tarea se puede mover");
assert.equal(ev.find((e) => e.refId === "a").readOnly, true);

// Lo atrasado se dice una vez, hoy; y la campaña no llena los resúmenes.
const late = data({ tasks: [{ id: "x", title: "Tarde", status: "todo", dueDate: iso(-3) }, { id: "y", title: "Mañana", status: "todo", dueDate: iso(1) }], campaigns: [{ id: "k", name: "C", start: iso(0), end: iso(6) }] });
const sums = daySummaries(late);
assert.deepEqual(sums.map((s) => [s.day, s.count]), [[iso(0), 1], [iso(1), 1]]);
assert.deepEqual(sums[0].lines, ["1 cosa atrasada"]);
assert.deepEqual(sums[1].lines, ["Mañana"]);

// Con muchas cosas, se enseñan cuatro y se cuenta el resto.
const many = daySummaries(data({ tasks: Array.from({ length: 6 }, (_, i) => ({ id: `m${i}`, title: `T${i}`, status: "todo", dueDate: iso(0) })) }));
assert.equal(many[0].lines.length, 5);
assert.equal(many[0].lines[4], "Y 2 más");
assert.equal(daySummaries(null).length, 0);
console.log("Calendario: todo bien.");
