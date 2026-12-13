// Pruebas de las reglas que el teléfono comparte con el escritorio (`src/lib/negocio-ajustes.ts`):
// espacios y su filtro, datos fiscales por espacio, catálogo, campañas, cobros y copias. Los casos
// son los de las pruebas de `desktop/crates/schwarck-core/src/{spaces,catalog,campaigns,dinero,backup}.rs`.
//
//   node --experimental-strip-types --no-warnings mobile/scripts/prueba-ajustes.mjs

import assert from "node:assert/strict";
import { register } from "node:module";

// Los módulos del teléfono importan sin extensión («./format»): se les pone «.ts».
register(
  "data:text/javascript," +
    encodeURIComponent(
      'export async function resolve(s, c, next) { try { return await next(s, c); } catch (e) { if (s.startsWith(".") && !s.endsWith(".ts")) return next(s + ".ts", c); throw e; } }',
    ),
);
const A = await import("../src/lib/negocio-ajustes.ts");

const base = () => ({
  settings: { currency: "USD", taxLabel: "IVA", taxRate: 16 },
  customers: [],
  catalog: [],
  paytemplates: [],
  docs: [],
  projects: [],
  tasks: [],
  time: [],
  expenses: [],
  vendors: [],
  categories: [],
  pages: [],
  leads: [],
  brands: [],
  campaigns: [],
  posts: [],
  spaces: [],
});

let groups = 0;
const group = (name, fn) => {
  fn();
  groups += 1;
  console.log(`ok · ${name}`);
};

group("claves de espacio sacadas del nombre", () => {
  assert.equal(A.spaceKeyFrom("Lion Fitness", []), "LF");
  assert.equal(A.spaceKeyFrom("Estudio", []), "EST");
  assert.equal(A.spaceKeyFrom("Estudio", ["EST"]), "EST2");
  assert.equal(A.spaceKeyFrom("Ñandú Árbol", []), "NA");
  assert.ok(A.validSpaceKey("GTC") && !A.validSpaceKey("1AB") && !A.validSpaceKey("A"));
});

group("un espacio no puede ir dentro de sí mismo ni de sus subdivisiones", () => {
  const spaces = [
    { id: "a", key: "AAA", name: "A" },
    { id: "b", key: "BBB", name: "B", parentId: "a" },
  ];
  assert.match(A.spaceProblem({ id: "a", key: "AAA", name: "A", parentId: "b" }, spaces), /subdivisiones/);
  assert.match(A.spaceProblem({ id: "c", key: "bbb", name: "C" }, spaces), /BBB/);
  assert.equal(A.spaceProblem({ id: "c", key: "CC", name: "C", parentId: "a" }, spaces), null);
  assert.deepEqual(A.withDescendants(spaces, "a"), ["a", "b"]);
  assert.equal(A.spacePath(spaces, "b"), "AAA › BBB");
});

group("el filtro por espacio deja lo de ese espacio y sus subdivisiones", () => {
  const d = base();
  d.spaces = [
    { id: "pbr", key: "PBR", name: "Patryk" },
    { id: "lan", key: "LAN", name: "Lanzamiento", parentId: "pbr" },
    { id: "gtc", key: "GTC", name: "GTC" },
  ];
  d.projects = [
    { id: "p1", name: "Web", status: "active", spaceId: "pbr" },
    { id: "p2", name: "App", status: "active", spaceId: "lan" },
    { id: "p3", name: "Otro", status: "active", spaceId: "gtc" },
  ];
  d.tasks = [
    { id: "t1", title: "a", status: "todo", projectId: "p1" },
    { id: "t2", title: "b", status: "todo", projectId: "p3" },
    { id: "t3", title: "c", status: "todo", spaceId: "pbr" },
    { id: "t4", title: "d", status: "todo" },
  ];
  d.time = [{ id: "e1", date: "2026-12-01", minutes: 30, taskId: "t1" }];
  d.docs = [
    { id: "d1", type: "invoice", status: "sent", projectId: "p2" },
    { id: "d2", type: "invoice", status: "sent" },
  ];
  d.brands = [{ id: "b1", name: "Marca", spaceId: "pbr" }];
  d.leads = [
    { id: "l1", name: "x", brandId: "b1" },
    { id: "l2", name: "y", spaceId: "gtc", brandId: "b1" },
  ];
  d.customers = [{ id: "c1", name: "Patricio" }];
  const v = A.filterBySpace(d, "pbr");
  assert.deepEqual(v.projects.map((x) => x.id), ["p1", "p2"]);
  assert.deepEqual(v.tasks.map((x) => x.id), ["t1", "t3"]);
  assert.deepEqual(v.time.map((x) => x.id), ["e1"]);
  assert.deepEqual(v.docs.map((x) => x.id), ["d1"]);
  assert.deepEqual(v.leads.map((x) => x.id), ["l1"], "un lead con espacio propio no toma el de su marca");
  assert.equal(v.customers.length, 1, "los clientes son del negocio entero");
  assert.equal(A.filterBySpace(d, ""), d);
});

group("lo nuevo nace en el espacio a la vista, salvo que lo traiga su proyecto o su marca", () => {
  const d = base();
  d.projects = [{ id: "p1", name: "Web", status: "active", spaceId: "pbr" }];
  d.brands = [{ id: "b1", name: "Marca", spaceId: "gtc" }];
  assert.equal(A.stampSpace(d, "tasks", { id: "t" }, "ffh").spaceId, "ffh");
  assert.equal(A.stampSpace(d, "tasks", { id: "t", projectId: "p1" }, "ffh").spaceId, undefined);
  assert.equal(A.stampSpace(d, "leads", { id: "l", brandId: "b1" }, "ffh").spaceId, undefined);
  assert.equal(A.stampSpace(d, "customers", { id: "c" }, "ffh").spaceId, undefined, "los clientes no llevan espacio");
  assert.equal(A.stampSpace(d, "tasks", { id: "t", spaceId: "tsm" }, "ffh").spaceId, "tsm");
  assert.equal(A.stampSpace(d, "tasks", { id: "t" }, "").spaceId, undefined);
});

group("cada espacio factura con los datos fiscales de su empresa", () => {
  const d = base();
  const ffh = { id: "ffh", key: "FFH", name: "FisioForHealth", customerId: "c1" };
  d.spaces = [ffh];
  d.customers = [{ id: "c1", name: "Patricio Fernández", company: "Patricio" }];
  // Se crean al guardar el espacio con datos.
  const c = A.customerWithSpaceBilling(d.customers[0], ffh, { legalName: "FisioForHealth C.A.", taxId: "J-1", address: "", email: "" }, "bp1");
  assert.equal(A.billingProfiles(c)[0].spaceId, "ffh");
  assert.equal(A.billingProfileFor(ffh, c).legalName, "FisioForHealth C.A.");
  // Un documento nuevo de ese espacio sale con ellos.
  d.customers = [c];
  const doc = A.withDocBilling(d, { id: "x", type: "invoice", status: "draft", customerId: "c1", spaceId: "ffh", customer: { name: "Patricio Fernández", company: "Patricio" } });
  assert.equal(doc.customer.company, "FisioForHealth C.A.");
  assert.equal(doc.customer.taxId, "J-1");
  assert.equal(doc.customer.name, "Patricio Fernández");
  // Sin espacio, los del cliente.
  const plain = A.withDocBilling(d, { id: "y", type: "invoice", status: "draft", customerId: "c1", customer: { company: "Patricio" } });
  assert.equal(plain.customer.company, "Patricio");
  // Vaciarlos devuelve el espacio a los del cliente.
  const cleared = A.customerWithSpaceBilling(c, ffh, { legalName: "", taxId: "", address: "", email: "" }, "bp2");
  assert.equal(A.billingProfiles(cleared)[0].spaceId, undefined);
  assert.equal(A.customerWithSpaceBilling(d.customers[0], { ...ffh, id: "otro" }, { legalName: "", taxId: "", address: "", email: "" }, "bp3"), null);
});

group("catálogo: unidades, precio y uso aunque se renombre", () => {
  assert.equal(A.unitText("hora", 1), "hora");
  assert.equal(A.unitText("hora", 2.5), "horas");
  assert.equal(A.unitText("dia", 1), "día");
  assert.equal(A.unitText("sesion", 3), "sesiones");
  assert.equal(A.unitText("", 3), "");
  assert.equal(A.unitText("kilo", 3), "kilo");
  const catalog = [
    { id: "c1", name: "Página web", price: 600, currency: "USD" },
    { id: "c2", name: "Logo", price: 120, currency: "USD" },
  ];
  const line = (name, qty, price, catalogId) => ({ id: name, name, qty, price, ...(catalogId ? { catalogId } : {}) });
  const docs = [
    { id: "1", type: "invoice", status: "sent", issueDate: "2026-03-01", items: [line("PAGINA WEB", 1, 500), line("Página web", 2, 100)] },
    { id: "2", type: "invoice", status: "paid", issueDate: "2026-05-01", items: [line("Sitio para la panadería", 1, 700, "c1")] },
    { id: "3", type: "quote", status: "sent", issueDate: "2026-06-01", items: [line("Logo", 1, 120, "c2")] },
    { id: "4", type: "invoice", status: "draft", issueDate: "2026-07-01", items: [line("Logo", 1, 999)] },
  ];
  const u = A.catalogUsage(catalog, docs, "2026-12-12");
  assert.deepEqual(u.get("c1"), { docs: 2, invoices: 2, billedYear: 1400, last: "2026-05-01" });
  assert.equal(u.get("c2").docs, 1, "los borradores no cuentan");
});

group("campañas: enlaces y lo gastado en anuncios", () => {
  assert.equal(A.cleanLink("tuweb.com/oferta"), "https://tuweb.com/oferta");
  assert.equal(A.cleanLink(""), "");
  assert.equal(A.cleanLink("javascript:alert(1)"), null);
  assert.equal(A.cleanLink("/relativo"), null);
  let c = { id: "c", spent: 50 };
  c = A.withAd(c, { id: "a", name: "A", channel: "instagram", status: "active", budget: 0, spent: 30, reach: 1000, clicks: 20, leads: 1 });
  assert.equal(c.spent, 80, "lo del anuncio se suma a lo que ya había");
  c = A.withAd(c, { ...A.adsOf(c)[0], spent: 10 });
  assert.equal(c.spent, 60);
  c = A.withoutAd(c, "a");
  assert.equal(c.spent, 50);
  assert.equal(A.adTotals([{ spent: 10, clicks: 5, reach: 100, status: "active" }]).cpc, 2);
});

group("cobros: por cobrar según el atraso", () => {
  const inv = (id, due, total, paid) => ({
    id,
    type: "invoice",
    status: "sent",
    currency: "USD",
    dueDate: due,
    items: [{ id: "i", name: "x", qty: 1, price: total }],
    payments: paid ? [{ id: "p", date: "2026-12-01", amount: paid }] : [],
  });
  const docs = [inv("a", "2026-12-20", 100, 0), inv("b", "2026-12-01", 200, 50), inv("c", "2026-09-01", 300, 0), inv("d", "2026-12-01", 80, 80)];
  const r = A.receivable(docs, "USD");
  assert.equal(r.sum, 550);
  assert.deepEqual(r.open.map((d) => d.id), ["c", "b", "a"], "la que vence antes primero");
  const b = A.aging(r.open, "USD", "2026-12-13");
  assert.deepEqual(b.map((x) => x.n), [1, 1, 0, 1]);
  assert.equal(A.collectedBetween(docs, "USD", "2026-12-01", "2026-12-31"), 130);
});

group("copias: formato de la web, limpieza y automáticas", () => {
  const d = base();
  d.customers = [{ id: "c1", name: "Ana" }];
  const { text, meta } = A.makeBackup(d, "manual", "mdb_1");
  const parsed = JSON.parse(text);
  assert.equal(parsed.version, 1);
  assert.equal(parsed.kind, "manual");
  assert.equal(meta.counts.customers, 1);
  const clean = A.cleanBackup({ data: { customers: [{ id: "c1" }, { id: "c1" }, { nope: 1 }], settings: { name: "X", updatedAt: "y" } } });
  assert.equal(clean.customers.length, 1, "sin repetidos ni filas sin id");
  assert.equal(clean.settings.updatedAt, undefined);
  assert.throws(() => A.cleanBackup({ hola: 1 }), /no es una copia/);
  assert.equal(A.backupKeep({}), 14);
  assert.equal(A.backupKeep({ backup: { keep: 1 } }), 3);
  assert.equal(A.backupKeep({ backup: { keep: 99 } }), 60);
  assert.ok(A.backupAutoOn({}) && !A.backupAutoOn({ backup: { auto: false } }));
});

group("el perfil y la numeración", () => {
  const p = A.profileOf({ logo: "", name: "Taller Rivas", email: "hola@rivas.com" }, 0);
  assert.equal(p.pct, 20);
  assert.equal(p.missingText, "Falta: logo, frase, RIF o NIF y 5 más.");
  const docs = [{ type: "invoice", number: "FAC-2026-0007" }, { type: "invoice", number: "FAC-2025-0040" }];
  assert.equal(A.nextNumber("invoice", docs, "2026-12-13"), "FAC-2026-0008");
  assert.equal(A.nextNumber("receipt", docs, "2026-12-13"), "REC-2026-0001");
});

console.log(`\n${groups} grupos de pruebas en verde.`);
