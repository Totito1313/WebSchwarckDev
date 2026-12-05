#!/usr/bin/env node
// Migración idempotente de Negocio: Cloudflare KV (backup JSON o API) -> Supabase Postgres.
//
// Uso:
//   node scripts/migrate-kv-to-supabase.mjs --backup ./negocio-2026-12-04.json --dry-run
//   SUPABASE_URL=... SUPABASE_SERVICE_ROLE_KEY=... node scripts/migrate-kv-to-supabase.mjs --backup ./negocio-2026-12-04.json --apply
//
// También admite --origin https://schwarckdev.com --cookie "panel=..." para leer directo de /api/admin/crm.

import fs from 'node:fs';
import path from 'node:path';

const args = process.argv.slice(2);
const argVal = (flag) => {
  const i = args.indexOf(flag);
  return i >= 0 ? args[i + 1] : '';
};
const APPLY = args.includes('--apply');
const BACKUP_PATH = argVal('--backup');
const ORIGIN = argVal('--origin');
const COOKIE = argVal('--cookie');

const SUPABASE_URL = process.env.SUPABASE_URL || 'https://zblcnysojrogwbflived.supabase.co';
const SERVICE_KEY = process.env.SUPABASE_SERVICE_ROLE_KEY || '';

const round2 = (n) => Math.round((Number(n) || 0) * 100) / 100;

function usage() {
  console.log(`Uso:
  node scripts/migrate-kv-to-supabase.mjs --backup <archivo.json> [--dry-run | --apply]
  node scripts/migrate-kv-to-supabase.mjs --origin <https://...> --cookie "<cookie>" [--dry-run | --apply]

Variables requeridas con --apply:
  SUPABASE_URL               (default: ${SUPABASE_URL})
  SUPABASE_SERVICE_ROLE_KEY  (service_role secret)`);
}

async function loadSource() {
  if (BACKUP_PATH) {
    const abs = path.resolve(BACKUP_PATH);
    return JSON.parse(fs.readFileSync(abs, 'utf8'));
  }
  if (ORIGIN && COOKIE) {
    const res = await fetch(`${ORIGIN.replace(/\/$/, '')}/api/admin/crm`, {
      headers: { cookie: COOKIE, accept: 'application/json' },
    });
    if (!res.ok) throw new Error(`Error leyendo ${ORIGIN}/api/admin/crm (${res.status})`);
    return await res.json();
  }
  usage();
  process.exit(1);
}

function computeDocTotals(doc) {
  const items = Array.isArray(doc.items) ? doc.items : [];
  const subtotal = round2(items.reduce((s, it) => s + (Number(it.qty) || 0) * (Number(it.price) || 0), 0));
  const discount = doc.discount
    ? round2(doc.discount.type === 'amount' ? Number(doc.discount.value) || 0 : (subtotal * (Number(doc.discount.value) || 0)) / 100)
    : 0;
  const base = round2(subtotal - discount);
  const tax = doc.tax ? round2((base * (Number(doc.tax.rate) || 0)) / 100) : 0;
  const withholding = doc.withholding
    ? round2(((doc.withholding.on === 'tax' ? tax : base) * (Number(doc.withholding.rate) || 0)) / 100)
    : 0;
  const shipping = doc.shipping ? round2(Number(doc.shipping.amount) || 0) : 0;
  const total = round2(base + tax - withholding + shipping);
  const paid = round2((doc.payments || []).reduce((s, p) => s + (Number(p.amount) || 0), 0));
  return { total, paid, due: round2(Math.max(0, total - paid)) };
}

function summarizeFinance(docs) {
  const byCur = {};
  for (const d of docs) {
    if (d.type !== 'invoice' || d.status === 'draft' || d.status === 'void') continue;
    const cur = d.currency || 'USD';
    if (!byCur[cur]) byCur[cur] = { count: 0, billed: 0, paid: 0, due: 0 };
    const t = computeDocTotals(d);
    byCur[cur].count += 1;
    byCur[cur].billed = round2(byCur[cur].billed + t.total);
    byCur[cur].paid = round2(byCur[cur].paid + t.paid);
    byCur[cur].due = round2(byCur[cur].due + t.due);
  }
  return byCur;
}

function mapRows(src) {
  const arr = (k) => (Array.isArray(src[k]) ? src[k] : []);
  const str = (v, fb = '') => (v == null ? fb : String(v));
  const num = (v) => (Number.isFinite(Number(v)) ? Number(v) : 0);

  const settings = src.settings && typeof src.settings === 'object'
    ? [{ id: 'default', data: src.settings }]
    : [];

  // Calcular secuencias máximas por serie (FAC-2026, COT-2026, REC-2026, PRO-2026)
  const seqMap = new Map();
  for (const d of arr('docs')) {
    const m = /^([A-Z]{3}-\d{4})-(\d+)$/.exec(str(d.number));
    if (m) seqMap.set(m[1], Math.max(seqMap.get(m[1]) || 0, Number(m[2])));
  }
  const sequences = [...seqMap.entries()].map(([series, last_num]) => ({ series, last_num }));

  const payments = [];
  const docs = arr('docs').map((d) => {
    for (const p of Array.isArray(d.payments) ? d.payments : []) {
      if (!p?.id) continue;
      payments.push({
        id: str(p.id),
        doc_id: str(d.id),
        date: str(p.date),
        amount: num(p.amount),
        method: str(p.method),
        note: str(p.note),
        receipt_id: str(p.receiptId),
        rate: p.rate != null && Number(p.rate) > 0 ? Number(p.rate) : null,
        rate_base: str(p.rateBase),
        rate_source: str(p.rateSource),
        data: p,
      });
    }
    return {
      id: str(d.id),
      type: str(d.type, 'invoice'),
      status: str(d.status, 'draft'),
      number: str(d.number),
      title: str(d.title),
      customer_id: str(d.customerId),
      project_id: str(d.projectId),
      issue_date: str(d.issueDate),
      due_date: str(d.dueDate),
      valid_until: str(d.validUntil),
      currency: str(d.currency, 'USD'),
      from_quote_id: str(d.fromQuoteId),
      invoice_id: str(d.invoiceId),
      data: d,
    };
  });

  // Eventos públicos desde src.pub (si existen)
  const docIds = new Set(docs.map((d) => d.id));
  const events = [];
  if (src.pub && typeof src.pub === 'object') {
    for (const [docId, pub] of Object.entries(src.pub)) {
      if (!docIds.has(docId) || !pub) continue;
      if (pub.viewedAt) {
        events.push({
          id: `migv_${docId}`.slice(0, 64),
          doc_id: docId,
          event_type: 'viewed',
          occurred_at: pub.viewedAt,
          data: { views: pub.views || 1 },
        });
      }
      if (pub.acceptedAt) {
        events.push({
          id: `miga_${docId}`.slice(0, 64),
          doc_id: docId,
          event_type: 'accepted',
          actor_name: str(pub.name),
          mode: str(pub.mode, 'typed'),
          occurred_at: pub.acceptedAt,
          data: pub,
        });
      }
      if (pub.declinedAt) {
        events.push({
          id: `migd_${docId}`.slice(0, 64),
          doc_id: docId,
          event_type: 'declined',
          reason: str(pub.reason),
          occurred_at: pub.declinedAt,
          data: pub,
        });
      }
    }
  }

  return [
    ['crm_settings', settings],
    ['crm_sequences', sequences],
    ['crm_customers', arr('customers').map((x) => ({ id: str(x.id), name: str(x.name), company: str(x.company), email: str(x.email), phone: str(x.phone), currency: str(x.currency, 'USD'), data: x }))],
    ['crm_catalog', arr('catalog').map((x) => ({ id: str(x.id), name: str(x.name), price: num(x.price), currency: str(x.currency, 'USD'), data: x }))],
    ['crm_paytemplates', arr('paytemplates').map((x) => ({ id: str(x.id), name: str(x.name), method: str(x.method), is_default: Boolean(x.isDefault), data: x }))],
    ['crm_vendors', arr('vendors').map((x) => ({ id: str(x.id), name: str(x.name), domain: str(x.domain), category_id: str(x.categoryId), data: x }))],
    ['crm_categories', arr('categories').map((x) => ({ id: str(x.id), name: str(x.name), archived: Boolean(x.archived), data: x }))],
    ['crm_brands', arr('brands').map((x) => ({ id: str(x.id), name: str(x.name), data: x }))],
    ['crm_campaigns', arr('campaigns').map((x) => ({ id: str(x.id), name: str(x.name), brand_id: str(x.brandId), status: str(x.status, 'planned'), start_date: str(x.start), end_date: str(x.end), data: x }))],
    ['crm_posts', arr('posts').map((x) => ({ id: str(x.id), title: str(x.title), brand_id: str(x.brandId), campaign_id: str(x.campaignId), status: str(x.status, 'idea'), date: str(x.date), data: x }))],
    ['crm_projects', arr('projects').map((x) => ({ id: str(x.id), name: str(x.name), code: str(x.code), customer_id: str(x.customerId), status: str(x.status, 'pending'), currency: str(x.currency, 'USD'), budget: num(x.budget), rate: num(x.rate), start_date: str(x.startDate), due_date: str(x.dueDate), data: x }))],
    ['crm_docs', docs],
    ['crm_doc_payments', payments],
    ['crm_doc_events', events],
    ['crm_tasks', arr('tasks').map((x) => ({ id: str(x.id), project_id: str(x.projectId), parent_id: str(x.parentId), num: Math.trunc(num(x.num)), title: str(x.title), status: str(x.status, 'todo'), priority: str(x.priority), due_date: str(x.dueDate), invoice_id: str(x.invoiceId), data: x }))],
    ['crm_time_entries', arr('time').map((x) => ({ id: str(x.id), project_id: str(x.projectId), task_id: str(x.taskId), date: str(x.date), minutes: num(x.minutes), running: Boolean(x.running), billable: x.billable !== false, invoice_id: str(x.invoiceId), data: x }))],
    ['crm_expenses', arr('expenses').map((x) => ({ id: str(x.id), title: str(x.title), amount: num(x.amount), currency: str(x.currency, 'USD'), date: str(x.date), vendor_id: str(x.vendorId), category_id: str(x.categoryId), data: x }))],
    ['crm_pages', arr('pages').map((x) => ({ id: str(x.id), title: str(x.title), parent_id: str(x.parentId), project_id: str(x.projectId), customer_id: str(x.customerId), data: x }))],
    ['crm_leads', arr('leads').map((x) => ({ id: str(x.id), name: str(x.name), company: str(x.company), stage: str(x.stage, 'new'), source: str(x.source, 'other'), value: num(x.value), currency: str(x.currency, 'USD'), customer_id: str(x.customerId), brand_id: str(x.brandId), campaign_id: str(x.campaignId), post_id: str(x.postId), next_at: str(x.nextAt), data: x }))],
  ];
}

async function upsertBatch(table, rows) {
  const CHUNK = 100;
  for (let i = 0; i < rows.length; i += CHUNK) {
    const chunk = rows.slice(i, i + CHUNK);
    const conflict = table === 'crm_sequences' ? 'series' : 'id';
    const res = await fetch(`${SUPABASE_URL}/rest/v1/${table}?on_conflict=${conflict}`, {
      method: 'POST',
      headers: {
        apikey: SERVICE_KEY,
        authorization: `Bearer ${SERVICE_KEY}`,
        'content-type': 'application/json',
        prefer: 'resolution=merge-duplicates,return=minimal',
      },
      body: JSON.stringify(chunk),
    });
    if (!res.ok) {
      const txt = await res.text().catch(() => '');
      throw new Error(`Fallo al migrar ${table} (lote ${i}): ${res.status} ${txt.slice(0, 200)}`);
    }
  }
}

async function main() {
  const src = await loadSource();
  const batches = mapRows(src);
  const fin = summarizeFinance(Array.isArray(src.docs) ? src.docs : []);

  console.log(`\n=== Migración KV -> Supabase (${APPLY ? 'APPLY' : 'DRY-RUN'}) ===`);
  for (const [table, rows] of batches) {
    console.log(`  ${table.padEnd(20)} ${String(rows.length).padStart(6)} filas`);
  }
  console.log('\nCuadre financiero de facturas activas (origen KV):');
  console.log(JSON.stringify(fin, null, 2));

  if (!APPLY) {
    console.log('\n[DRY-RUN] Sin escrituras. Ejecuta con --apply y SUPABASE_SERVICE_ROLE_KEY para migrar.');
    return;
  }
  if (!SERVICE_KEY) {
    throw new Error('Falta SUPABASE_SERVICE_ROLE_KEY para ejecutar --apply.');
  }

  for (const [table, rows] of batches) {
    if (!rows.length) continue;
    await upsertBatch(table, rows);
    console.log(`  ✓ ${table}: ${rows.length} filas sincronizadas`);
  }
  console.log('\nMigración completada. Recuerda mantener KV en solo-lectura durante 30 días como respaldo.');
}

main().catch((err) => {
  console.error('ERROR:', err.message || err);
  process.exit(1);
});
