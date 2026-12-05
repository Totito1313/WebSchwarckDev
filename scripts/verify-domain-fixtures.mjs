#!/usr/bin/env node
// Verifica shared/domain-fixtures/finance.json contra la lógica canónica JS/TS.
// El mismo JSON se validará en Rust (`cargo test`) en desktop/crates/schwarck-core.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const fixtures = JSON.parse(fs.readFileSync(path.join(root, 'shared/domain-fixtures/finance.json'), 'utf8'));
const contract = JSON.parse(fs.readFileSync(path.join(root, 'shared/sync-contract.json'), 'utf8'));

// Implementación canónica espejo de mobile/src/lib/negocio-calc.ts y src/negocio-core.js
const round2 = (n) => Math.round((Number(n) || 0) * 100) / 100;
const STRENGTH = { EUR: 4, USD: 3, USDT: 2, VES: 1 };
const strongest = (a, b) => ((STRENGTH[a] || 0) >= (STRENGTH[b] || 0) ? a : b);

function convert(amount, from, to, rate) {
  if (from === to) return amount;
  if (!(Number(rate) > 0)) return null;
  return strongest(from, to) === from ? amount * Number(rate) : amount / Number(rate);
}

function docTotals(doc) {
  const items = doc.items || [];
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
  return { subtotal, discount, base, tax, withholding, shipping, total, paid, due: round2(Math.max(0, total - paid)) };
}

function docStatus(doc, today, pub) {
  if (doc.type === 'receipt') return 'issued';
  if (doc.type === 'quote' || doc.type === 'proposal') {
    if (pub?.acceptedAt) return 'accepted';
    if (pub?.declinedAt) return 'declined';
    if (['draft', 'void', 'accepted', 'declined'].includes(doc.status)) return doc.status;
    if (doc.validUntil && doc.validUntil < today) return 'expired';
    return pub?.viewedAt || doc.status === 'viewed' ? 'viewed' : 'sent';
  }
  if (doc.status === 'draft' || doc.status === 'void') return doc.status;
  const t = docTotals(doc);
  if (t.total > 0 && t.paid >= t.total - 0.005) return 'paid';
  if (doc.dueDate && doc.dueDate < today) return 'overdue';
  return t.paid > 0 ? 'partial' : 'pending';
}

function parseAmount(text) {
  const raw = String(text || '').trim().replace(/\s/g, '').replace(/[^\d.,-]/g, '');
  if (!raw) return 0;
  const lastComma = raw.lastIndexOf(',');
  const lastDot = raw.lastIndexOf('.');
  let normalized;
  if (lastComma > lastDot) {
    normalized = raw.replace(/\./g, '').replace(',', '.');
  } else if (lastDot > lastComma) {
    const decimals = raw.length - lastDot - 1;
    normalized = lastComma === -1 && decimals === 3 && raw.split('.').length === 2 ? raw.replace(/\./g, '') : raw.replace(/,/g, '');
  } else {
    normalized = raw;
  }
  const n = Number(normalized);
  return Number.isFinite(n) ? n : 0;
}

let passed = 0;

// 1. Validar contrato sync
assert.equal(contract.cursorColumn, 'server_updated_at');
assert.equal(contract.tombstoneColumn, 'deleted_at');
assert.ok(contract.tables.crm.length >= 19, 'Faltan tablas CRM en sync-contract.json');
assert.ok(contract.tables.portal.length >= 17, 'Faltan tablas Portal en sync-contract.json');
passed += 1;

// 2. docTotals
for (const c of fixtures.docTotals) {
  assert.deepEqual(docTotals(c.doc), c.expected, `docTotals: ${c.name}`);
  passed += 1;
}

// 3. convert
for (const c of fixtures.convert) {
  const got = convert(c.amount, c.from, c.to, c.rate);
  if (c.expected === null) assert.equal(got, null, `convert: ${c.name}`);
  else assert.equal(round2(got), round2(c.expected), `convert: ${c.name}`);
  passed += 1;
}

// 4. docStatus
for (const c of fixtures.docStatus) {
  assert.equal(docStatus(c.doc, c.today, c.pub), c.expected, `docStatus: ${c.name}`);
  passed += 1;
}

// 5. parseAmount
for (const c of fixtures.parseAmount) {
  assert.equal(parseAmount(c.input), c.expected, `parseAmount: ${c.input}`);
  passed += 1;
}

console.log(`OK: ${passed} checks passed (sync-contract + domain-fixtures)`);
