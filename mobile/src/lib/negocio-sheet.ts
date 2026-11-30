// La hoja de un documento (factura, cotización, propuesta) como página HTML.
//
// Es el mismo dibujo que hace el panel web en src/negocio-sheet.js (renderSheet y
// renderBlocks en modo lectura) con el mismo CSS, para que lo que se ve en la app,
// el PDF que se comparte y el enlace del cliente sean la misma hoja. Se usa en la
// vista previa (WebView) y para imprimir a PDF (expo-print).

import { encode } from "uqr";

import { blockHasContent, proposalBlocks } from "./negocio-proposals";
import type { ProposalBlock, ProposalItem } from "./negocio-proposals";
import { NG_CURRENCIES, amountText, docTotals, round2, strongest, unitName } from "./negocio-calc";
import type { NgDoc } from "./negocio-types";

export const SHEET_ACCENTS: Record<string, string> = {
  ink: "#16181b",
  cyan: "#0096b0",
  blue: "#0071bc",
  green: "#1f9d46",
  violet: "#7c4dc9",
  orange: "#e0620c",
};
export const DEFAULT_SHEET_STYLE = {
  layout: "bold",
  font: "inter",
  accent: "ink",
  cover: "none",
  logoSize: 44,
};
export const DOC_TITLE: Record<string, string> = {
  invoice: "Factura",
  quote: "Cotización",
  receipt: "Recibo",
  proposal: "Propuesta",
};

export const accentColor = (key?: unknown): string =>
  SHEET_ACCENTS[String(key)] ||
  (/^#[0-9a-f]{6}$/i.test(String(key || "")) ? String(key) : SHEET_ACCENTS.ink);

type Style = typeof DEFAULT_SHEET_STYLE;
type Party = Record<string, string | undefined>;

// ── Utilidades ──

const ESC: Record<string, string> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  '"': "&quot;",
  "'": "&#39;",
};
const esc = (v: unknown): string => String(v ?? "").replace(/[&<>"']/g, (c) => ESC[c]);

const MONTHS = [
  "ene",
  "feb",
  "mar",
  "abr",
  "may",
  "jun",
  "jul",
  "ago",
  "sept",
  "oct",
  "nov",
  "dic",
];
/** "21 mar 2026", como `dateText` del panel. */
export function sheetDate(iso?: string): string {
  if (!iso || !/^\d{4}-\d{2}-\d{2}/.test(iso)) return "";
  const [y, m, d] = iso.slice(0, 10).split("-").map(Number);
  return `${d} ${MONTHS[m - 1]} ${y}`;
}

/** Cantidades sin decimales de sobra: 1 · 2,5 · 1.250. */
function numText(v: unknown): string {
  const n = Number(v) || 0;
  const fixed = Math.abs(n).toFixed(4).replace(/0+$/, "").replace(/\.$/, "");
  const [int, dec] = fixed.split(".");
  const grouped = int.replace(/\B(?=(\d{3})+(?!\d))/g, ".");
  return `${n < 0 ? "−" : ""}${grouped}${dec ? `,${dec}` : ""}`;
}

/** Igual que `money` del panel (el de la app no deja el signo pegado en monedas de letras). */
function money(value: number, code = "USD"): string {
  const c = NG_CURRENCIES[code] || { sign: code, after: true };
  const n = amountText(value);
  const text = c.after ? `${n} ${c.sign}` : c.sign.length > 1 ? `${c.sign} ${n}` : `${c.sign}${n}`;
  return value < -0.004 ? `−${text}` : text;
}

function safeLink(text?: unknown): string {
  const raw = String(text || "").trim();
  return /^https?:\/\/[^\s]+$/i.test(raw) ? raw : "";
}

/** QR como SVG, dibujado aquí: el enlace no sale a ningún servicio. */
function qrSvg(text: string): string {
  const { data, size } = encode(text, { ecc: "M", border: 0 });
  let d = "";
  data.forEach((row, y) =>
    row.forEach((on, x) => {
      if (on) d += `M${x} ${y}h1v1h-1z`;
    })
  );
  return `<svg viewBox="0 0 ${size} ${size}" shape-rendering="crispEdges" role="img" aria-label="Código QR del enlace de pago"><path d="${d}"/></svg>`;
}

const lines = (cls: string, ...values: unknown[]): string =>
  values
    .filter(Boolean)
    .flatMap((v) => String(v).split("\n"))
    .map((t) => `<span class="sh-line${cls ? ` ${cls}` : ""}">${esc(t)}</span>`)
    .join("");
const label = (t: string): string => `<span class="sh-label">${esc(t)}</span>`;

// ── Partes de la hoja ──

export interface SheetOptions {
  /** Logo del negocio (data: o https:). */
  logo?: string;
  /** Imágenes del panel ya descargadas: url → data:… (las que no estén se omiten). */
  images?: Record<string, string>;
  /** "preview": papel sobre fondo gris, para la app. "print": solo la hoja, para el PDF. */
  mode?: "preview" | "print";
}

function imgSrc(url: unknown, images: Record<string, string>): string {
  const u = String(url || "");
  if (!u) return "";
  if (images[u]) return images[u];
  if (/^data:image\//i.test(u) || /^https:\/\//i.test(u)) return u;
  return "";
}

function itemsTable(doc: NgDoc, images: Record<string, string>): string {
  const cur = doc.currency || "USD";
  const isReceipt = doc.type === "receipt";
  const rows = (doc.items || [])
    .filter((it) => it.name || it.price)
    .map((it) => {
      const src = imgSrc(it.image, images);
      return `<div class="sh-item">
        <div class="sh-item-desc${src ? " has-media" : ""}">
          ${src ? `<div class="sh-item-media"><img src="${esc(src)}" alt=""></div>` : ""}
          <div class="sh-item-fields"><span class="sh-line is-strong">${esc(it.name)}</span>${it.description ? `<span class="sh-line is-soft">${esc(it.description)}</span>` : ""}</div>
        </div>
        <span class="sh-num">${isReceipt ? "" : esc(numText(it.qty))}</span>
        <span class="sh-num">${isReceipt ? "" : esc(amountText(Number(it.price) || 0))}</span>
        <span class="sh-amount">${esc(money((Number(it.qty) || 0) * (Number(it.price) || 0), cur))}</span>
      </div>`;
    })
    .join("");
  return `<section class="sh-items">
    <div class="sh-items-head"><span>${isReceipt ? "Concepto" : "Descripción"}</span><span>${isReceipt ? "" : "Cant."}</span><span>${isReceipt ? "" : "Precio"}</span><span>Importe</span></div>
    ${rows}
  </section>`;
}

function totalsBox(doc: NgDoc): string {
  const cur = doc.currency || "USD";
  const t = docTotals(doc);
  const f = (doc.from || {}) as Party;
  const row = (text: string, value: string, cls = "") =>
    `<div class="sh-row ${cls}"><span>${esc(text)}</span><b>${esc(value)}</b></div>`;
  let out = "";
  if (doc.type !== "receipt") out += row("Subtotal", money(t.subtotal, cur));
  if (doc.discount) {
    out += row(
      doc.discount.type === "amount" ? "Descuento" : `Descuento ${numText(doc.discount.value)}%`,
      money(-t.discount, cur)
    );
  }
  if (doc.tax)
    out += row(
      `${String(doc.tax.label || "Impuesto")} ${numText(doc.tax.rate)}%`,
      money(t.tax, cur)
    );
  if (doc.withholding) {
    out += row(
      `Retención ${numText(doc.withholding.rate)}% ${doc.withholding.on === "tax" ? "del impuesto" : "de la base"}`,
      money(-t.withholding, cur)
    );
  }
  if (doc.shipping) out += row(String(doc.shipping.label || "Otro cargo"), money(t.shipping, cur));
  out += `<div class="sh-grand"><span>${doc.type === "receipt" ? "Total recibido" : "Total"}</span><b>${esc(money(t.total, cur))}</b></div>`;
  const e = doc.equiv as
    { currency?: string; rate?: number; source?: string; date?: string } | null | undefined;
  if (e && Number(e.rate) > 0 && e.currency) {
    const strong = strongest(cur, e.currency);
    const v = strong === cur ? t.total * Number(e.rate) : t.total / Number(e.rate);
    out += `<div class="sh-equiv">${row("Equivale a", money(round2(v), e.currency))}<div class="sh-rate">${esc(
      `1 ${unitName(strong)} = ${numText(e.rate)} ${unitName(strong === cur ? e.currency : cur)} · ${e.source || ""}, ${sheetDate(e.date || doc.issueDate)}`
    )}</div></div>`;
  }
  if (doc.type === "invoice" && t.paid > 0) {
    out +=
      row("Pagado", money(-t.paid, cur), "is-soft") +
      row("Saldo pendiente", money(t.due, cur), "sh-due");
  }
  if (doc.signature !== false && (f.signature || f.name)) {
    out += `<div class="sh-sign"><span class="sh-sign-name">${esc(f.signature || f.name)}</span><small>${esc(f.name || "")}</small></div>`;
  }
  return `<div class="sh-totals">${out}</div>`;
}

function payBox(doc: NgDoc): string {
  const cur = doc.currency || "USD";
  if (doc.type === "receipt") {
    const after = doc.balanceAfter as number | undefined;
    return `<div class="sh-pay">${label("Forma de pago")}<b class="sh-static">${esc(doc.method || "Sin indicar")}</b>${
      after != null
        ? `${label("Saldo pendiente de la factura")}<span class="sh-static">${esc(money(Number(after), cur))}</span>`
        : ""
    }</div>`;
  }
  const p = doc.payment as
    | { name?: string; fields?: { label?: string; value?: string }[]; link?: string }
    | null
    | undefined;
  if (!p) return `<div class="sh-pay"></div>`;
  const t = docTotals(doc);
  const link =
    doc.status === "void" || (doc.type === "invoice" && t.due <= 0.004) ? "" : safeLink(p.link);
  const fields = (p.fields || []).filter((x) => x.value);
  return `<div class="sh-pay">
    ${label("Datos de pago")}
    ${p.name ? `<b class="sh-static">${esc(p.name)}</b>` : ""}
    ${fields.length ? `<dl class="sh-kv is-static">${fields.map((x) => `<div><dt>${esc(x.label)}</dt><dd>${esc(x.value)}</dd></div>`).join("")}</dl>` : ""}
    ${
      link
        ? `<div class="sh-qr-box"><div class="sh-qr">${qrSvg(link)}</div><div class="sh-qr-text"><b>Escanea para pagar</b><a class="sh-paybtn" href="${esc(link)}">Pagar en línea</a><small>${esc(link)}</small></div></div>`
        : ""
    }
  </div>`;
}

function foot(doc: NgDoc): string {
  return `<div class="sh-foot">${payBox(doc)}${totalsBox(doc)}</div>`;
}

const initialsOf = (name?: string): string =>
  String(name || "")
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0]?.toUpperCase() || "")
    .join("");

function blockBody(b: ProposalBlock, doc: NgDoc, images: Record<string, string>): string {
  const items: ProposalItem[] = b.items || [];
  const t = (v: unknown, cls = "") =>
    v ? `<span class="pb-t${cls ? ` ${cls}` : ""}">${esc(v)}</span>` : "";
  const p = (v: unknown, cls = "") =>
    v ? `<p class="pb-p${cls ? ` ${cls}` : ""}">${esc(v)}</p>` : "";
  switch (b.kind) {
    case "intro":
    case "text":
      return p(b.body, "pb-body");
    case "goals":
      return `<ol class="pb-goals">${items
        .map(
          (it, i) =>
            `<li><span class="pb-num">${i + 1}</span><div>${t(it.title, "pb-strong")}${p(it.text, "is-soft")}</div></li>`
        )
        .join("")}</ol>`;
    case "scope":
      return `<div class="pb-grid">${items.map((it) => `<div class="pb-cell">${t(it.title, "pb-strong")}${p(it.text, "is-soft")}</div>`).join("")}</div>`;
    case "timeline":
      return `<ol class="pb-timeline">${items
        .map(
          (it) =>
            `<li>${t(it.when, "pb-when")}${t(it.title, "pb-strong")}${p(it.text, "is-soft")}</li>`
        )
        .join("")}</ol>`;
    case "team":
      return `<div class="pb-team">${items
        .map(
          (it) =>
            `<div class="pb-person"><span class="pb-avatar">${esc(initialsOf(it.name))}</span>${t(it.name, "pb-strong")}${t(it.role, "is-soft")}${p(it.text, "is-soft")}</div>`
        )
        .join("")}</div>`;
    case "testimonials":
      return `<div class="pb-quotes">${items
        .map(
          (it) =>
            `<figure class="pb-quote">${p(it.quote, "pb-quote-text")}<figcaption>${t(it.name, "pb-strong")}${t(it.role, "is-soft")}</figcaption></figure>`
        )
        .join("")}</div>`;
    case "work":
      return `<div class="pb-work">${items
        .map((it) => {
          const src = imgSrc(it.image, images);
          return `<figure class="pb-shot">${src ? `<img src="${esc(src)}" alt="${esc(it.title)}">` : ""}${t(it.title, "pb-strong")}${p(it.text, "is-soft")}</figure>`;
        })
        .join("")}</div>`;
    case "image": {
      const src = imgSrc(b.image, images);
      if (!src) return "";
      return `<figure class="pb-figure"><img src="${esc(src)}" alt="${esc(b.caption || b.title)}">${b.caption ? `<span class="pb-t pb-caption is-soft">${esc(b.caption)}</span>` : ""}</figure>`;
    }
    case "pricing":
      return itemsTable(doc, images) + foot(doc);
    default:
      return "";
  }
}

function proposalContent(doc: NgDoc, images: Record<string, string>): string {
  return proposalBlocks(doc)
    .filter((b) => b.kind === "pricing" || blockHasContent(b))
    .map((b) => {
      const body = blockBody(b, doc, images);
      if (!body && b.kind !== "pricing") return "";
      return `<section class="pb pb--${esc(b.kind)}"><header class="pb-head">${b.title ? `<h2 class="pb-title">${esc(b.title)}</h2>` : ""}</header>${body}</section>`;
    })
    .join("");
}

/** La hoja (el <article>) sin la página alrededor. */
export function sheetArticle(doc: NgDoc, opts: SheetOptions = {}): string {
  const images = opts.images || {};
  const st: Style = { ...DEFAULT_SHEET_STYLE, ...((doc.style as Partial<Style>) || {}) };
  const f = (doc.from || {}) as Party;
  const c = (doc.customer || {}) as Party;
  const isProposal = doc.type === "proposal";
  const logoSize = Math.max(20, Math.min(120, Number(st.logoSize) || 44));
  const logo =
    opts.logo && (/^data:image\//i.test(opts.logo) || /^https:\/\//i.test(opts.logo))
      ? opts.logo
      : "";

  const parties = `<section class="sh-parties">
    <div class="sh-party">${label("De")}${lines("is-strong", f.name)}${lines("", f.taxId, f.email, f.phone, f.website, f.address)}</div>
    <div class="sh-party">${label(doc.type === "invoice" ? "Facturar a" : doc.type === "receipt" ? "Recibido de" : "Preparada para")}${lines("is-strong", c.name)}${lines("", c.company, c.taxId, c.email, c.phone, c.address)}</div>
    <div class="sh-dates">
      ${label(doc.type === "receipt" ? "Fecha del pago" : "Emisión")}<span class="sh-line">${esc(sheetDate(doc.issueDate))}</span>
      ${doc.type === "invoice" && doc.dueDate ? `${label("Vence")}<span class="sh-line">${esc(sheetDate(doc.dueDate))}</span>` : ""}
      ${(doc.type === "quote" || doc.type === "proposal") && doc.validUntil ? `${label("Válida hasta")}<span class="sh-line">${esc(sheetDate(doc.validUntil))}</span>` : ""}
      ${doc.type === "receipt" && doc.invoiceNumber ? `${label("Factura")}<span class="sh-line">${esc(doc.invoiceNumber)}</span>` : ""}
    </div>
  </section>`;

  const content = isProposal ? proposalContent(doc, images) : itemsTable(doc, images) + foot(doc);
  const sections = ((doc.sections as { title?: string; body?: string }[] | undefined) || []).filter(
    (s) => s.title || s.body
  );

  return `<article class="ng-sheet is-static" data-layout="${esc(st.layout)}" data-font="${esc(st.font)}" data-cover="${esc(st.cover)}" data-type="${esc(doc.type)}" style="--accent:${esc(accentColor(st.accent))};--logo:${logoSize}px">
    ${st.cover !== "none" ? `<div class="sh-cover" aria-hidden="true"><i></i><i></i><i></i></div>` : ""}
    <div class="sh-body">
      <header class="sh-top">
        ${logo ? `<img class="sh-logo" src="${esc(logo)}" alt="${esc(f.name)}">` : `<span class="sh-logo is-empty"></span>`}
        <span class="sh-num"><span class="sh-hash">#</span><span>${esc(doc.number || "")}</span></span>
      </header>
      <h1 class="sh-title${isProposal ? " is-proposal" : ""}">${esc(isProposal ? doc.title || "Propuesta" : DOC_TITLE[String(doc.type)] || "")}</h1>
      ${parties}
      ${content}
      ${doc.notes ? `<p class="sh-notes sh-static-p">${esc(doc.notes)}</p>` : ""}
      ${
        sections.length
          ? `<section class="sh-sections">${sections
              .map(
                (s) =>
                  `<div class="sh-section">${s.title ? `<span class="sh-section-title">${esc(s.title)}</span>` : ""}${s.body ? `<p class="sh-static-p">${esc(s.body)}</p>` : ""}</div>`
              )
              .join("")}</section>`
          : ""
      }
    </div>
  </article>`;
}

/** Página HTML completa, lista para la WebView o para imprimir a PDF. */
export function sheetHtml(doc: NgDoc, opts: SheetOptions = {}): string {
  const mode = opts.mode || "preview";
  return `<!doctype html>
<html lang="es"><head><meta charset="utf-8">
<meta name="viewport" content="width=${mode === "preview" ? 820 : 794}">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Allura&family=DM+Sans:wght@400;500;700&family=Inter:wght@400;500;600;700;800&family=JetBrains+Mono:wght@400;500;700&display=swap">
<style>${SHEET_CSS}${mode === "print" ? PRINT_CSS : PREVIEW_CSS}</style>
<title>${esc(`${DOC_TITLE[String(doc.type)] || "Documento"} ${doc.number || ""}`.trim())}</title>
</head><body class="is-${mode}">${sheetArticle(doc, opts)}</body></html>`;
}

/** Las imágenes del panel que usa la hoja (para descargarlas antes con la sesión). */
export function sheetImageUrls(doc: NgDoc): string[] {
  const out = new Set<string>();
  for (const it of doc.items || []) if (it.image) out.add(String(it.image));
  if (doc.type === "proposal") {
    for (const b of proposalBlocks(doc)) {
      if (b.image) out.add(String(b.image));
      for (const it of b.items || []) if (it.image) out.add(String(it.image));
    }
  }
  return [...out].filter((u) => !/^data:/i.test(u) && !/^https:\/\//i.test(u));
}

// ── CSS (el de src/negocio.css y src/negocio-propuesta.css, solo lectura) ──

const SHEET_CSS = `
*{box-sizing:border-box}
html,body{margin:0;padding:0}
body{-webkit-text-size-adjust:100%;-webkit-print-color-adjust:exact;print-color-adjust:exact}
.ng-sheet{--sh-ink:#16181b;--sh-soft:#686f76;--sh-faint:#9aa1a8;--sh-line:#e6eaee;--sh-band:#f2f5f8;--sh-font:'Inter',-apple-system,system-ui,sans-serif;--pad:48px;position:relative;width:100%;overflow:hidden;background:#fff;color:var(--sh-ink);font-family:var(--sh-font);font-size:15px;line-height:1.45}
.ng-sheet[data-font='dm']{--sh-font:'DM Sans',-apple-system,system-ui,sans-serif}
.ng-sheet[data-font='mono']{--sh-font:'JetBrains Mono',ui-monospace,monospace;font-size:14px}
.sh-body{padding:var(--pad)}
.sh-cover{position:relative;height:132px;overflow:hidden;isolation:isolate}
.sh-cover i{position:absolute;z-index:-1;border-radius:50%;filter:blur(36px)}
.ng-sheet[data-cover='sky'] .sh-cover{background:linear-gradient(#cfe9f8,#fff8ec)}
.ng-sheet[data-cover='sky'] .sh-cover i:nth-child(1){top:30%;left:-6%;width:46%;height:60%;background:#86e6f2;opacity:.7}
.ng-sheet[data-cover='sky'] .sh-cover i:nth-child(2){top:20%;right:-8%;width:44%;height:60%;background:#95bcff;opacity:.6}
.ng-sheet[data-cover='sky'] .sh-cover i:nth-child(3){bottom:-30%;left:30%;width:50%;height:70%;background:#fff1cf}
.ng-sheet[data-cover='deep'] .sh-cover{background:#15181c}
.ng-sheet[data-cover='deep'] .sh-cover i:nth-child(1){top:10%;left:4%;width:46%;height:70%;background:#0e7f9a;opacity:.75}
.ng-sheet[data-cover='deep'] .sh-cover i:nth-child(2){top:30%;right:0;width:44%;height:70%;background:#2a54c9;opacity:.6}
.ng-sheet[data-cover='deep'] .sh-cover i:nth-child(3){bottom:-40%;left:36%;width:40%;height:70%;background:#8e5bd6;opacity:.4}
.sh-top{display:flex;align-items:flex-start;justify-content:space-between;gap:16px}
.sh-logo{width:auto;height:var(--logo);max-width:50%;object-fit:contain;object-position:left center}
.sh-logo.is-empty{width:1px}
.sh-num{display:flex;gap:8px;padding-top:4px;font-weight:600;font-variant-numeric:tabular-nums;white-space:nowrap}
.sh-hash{color:var(--sh-faint)}
.sh-title{margin:26px 0 40px;color:var(--accent);font-size:84px;font-weight:800;line-height:.9;letter-spacing:-.05em;text-transform:uppercase;overflow-wrap:anywhere}
.ng-sheet[data-font='mono'] .sh-title{letter-spacing:-.04em;font-weight:700}
.ng-sheet[data-layout='classic'] .sh-title{margin:22px 0 30px;font-size:26px;font-weight:600;letter-spacing:.16em;line-height:1.1}
.sh-title.is-proposal{margin:22px 0 30px;font-size:48px;line-height:1.04;letter-spacing:-.035em;text-transform:none}
.ng-sheet[data-layout='classic'] .sh-title.is-proposal{font-size:30px;letter-spacing:-.02em}
.sh-label{display:block;margin-bottom:6px;color:var(--sh-faint);font-size:11px;font-weight:600;letter-spacing:.1em;text-transform:uppercase}
.sh-parties{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr) auto;gap:28px;margin-bottom:36px}
.sh-party,.sh-dates{display:grid;align-content:start}
.sh-dates{justify-items:end;text-align:right}
.sh-dates .sh-label:not(:first-child){margin-top:14px}
.sh-static{padding:3px 0;font-weight:500}
.sh-line{display:block;padding:3px 0;overflow-wrap:anywhere}
.sh-line.is-strong{font-weight:600}
.sh-line.is-soft{color:var(--sh-soft);font-size:.93em}
.sh-items-head,.sh-item{display:grid;grid-template-columns:minmax(0,1fr) 70px 110px 120px;gap:12px;align-items:start}
.sh-items-head{margin:0;padding:10px 8px;border-radius:8px;background:color-mix(in srgb,var(--accent) 6%,var(--sh-band));color:var(--sh-soft);font-size:11px;font-weight:600;letter-spacing:.1em;text-transform:uppercase}
.sh-items-head span:not(:first-child){text-align:right}
.sh-item{position:relative;padding:14px 8px;border-bottom:1px solid var(--sh-line);break-inside:avoid}
.sh-item .sh-num{display:block;padding:3px 0;font-weight:400;font-variant-numeric:tabular-nums;text-align:right}
.sh-item-desc{display:grid;min-width:0}
.sh-item-desc.has-media{grid-template-columns:56px minmax(0,1fr);align-items:start;gap:12px}
.sh-item-fields{display:grid;min-width:0}
.sh-item-media{position:relative;width:56px;height:56px;overflow:hidden;border-radius:12px;background:var(--sh-band)}
.sh-item-media img{width:100%;height:100%;object-fit:cover}
.sh-amount{padding:3px 0;font-weight:600;font-variant-numeric:tabular-nums;text-align:right;white-space:nowrap}
.sh-foot{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,330px);gap:40px;align-items:start;margin-top:32px;break-inside:avoid}
.sh-pay{display:grid;align-content:start;gap:4px;min-width:0}
.sh-pay>.sh-label~.sh-label{margin-top:12px}
.sh-kv{display:grid;margin:2px 0 0}
.sh-kv.is-static>div{display:grid;grid-template-columns:minmax(80px,130px) minmax(0,1fr);gap:8px;padding:3px 0}
.sh-kv.is-static dt{color:var(--sh-soft)}
.sh-kv.is-static dd{margin:0}
.sh-qr-box{display:flex;align-items:center;gap:14px;margin-top:12px}
.sh-qr{flex:none;width:100px;height:100px;padding:7px;border:1px solid var(--sh-line);border-radius:14px;background:#fff}
.sh-qr svg{display:block;width:100%;height:100%}
.sh-qr path{fill:var(--sh-ink)}
.sh-qr-text{display:grid;justify-items:start;gap:8px;min-width:0}
.sh-qr-text b{font-size:14px;font-weight:600}
.sh-qr-text small{color:var(--sh-soft);font-size:12px;overflow-wrap:anywhere}
.sh-paybtn{display:inline-flex;align-items:center;gap:6px;padding:8px 14px;border-radius:20px;background:var(--accent);color:#fff;font-size:14px;font-weight:500;text-decoration:none}
.sh-totals{display:grid;gap:2px;min-width:0}
.sh-row{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:6px 0}
.sh-row>b{font-weight:600;font-variant-numeric:tabular-nums;white-space:nowrap}
.sh-row.is-soft{color:var(--sh-soft)}
.sh-grand{display:flex;align-items:baseline;justify-content:space-between;gap:12px;margin-top:6px;padding:14px 0 8px;border-top:2px solid var(--sh-ink)}
.sh-grand>span{font-weight:600}
.sh-grand>b{color:var(--accent);font-size:28px;font-weight:700;letter-spacing:-.03em;font-variant-numeric:tabular-nums;white-space:nowrap}
.sh-equiv{display:grid;gap:2px;margin-top:6px;padding:8px 12px 10px;border-radius:14px;background:#f5f8fa}
.sh-rate{color:var(--sh-soft);font-size:13px}
.sh-due{font-weight:600}
.sh-sign{display:grid;justify-items:end;gap:2px;margin-top:26px;break-inside:avoid}
.sh-sign-name{padding:0 6px 6px;border-bottom:1px solid var(--sh-line);font-family:'Allura',cursive;font-size:42px;line-height:1}
.sh-sign small{color:var(--sh-faint);font-size:12px}
.sh-notes{margin-top:34px;color:var(--sh-soft)}
.sh-static-p{margin:0;white-space:pre-wrap}
.sh-sections{display:grid;gap:18px;margin-top:22px}
.sh-section{display:grid;gap:2px;break-inside:avoid}
.sh-section-title{display:block;margin-bottom:4px;color:var(--sh-soft);font-size:12px;font-weight:600;letter-spacing:.08em;text-transform:uppercase}
.pb{position:relative;margin-top:36px;break-inside:avoid}
.pb-head{display:flex;align-items:center;gap:8px;margin-bottom:14px}
.pb-title{margin:0;font-size:22px;font-weight:700;letter-spacing:-.02em}
.pb-t{display:block;padding:3px 0}
.pb-p{margin:0;padding:3px 0;white-space:pre-wrap}
.pb-strong{font-weight:600}
.pb .is-soft{color:var(--sh-soft)}
.pb-body{font-size:16px;line-height:1.6}
.pb-goals{display:grid;gap:14px;margin:0;padding:0;list-style:none}
.pb-goals li{display:grid;grid-template-columns:30px minmax(0,1fr);align-items:start;gap:12px}
.pb-num{display:grid;place-items:center;width:28px;height:28px;margin-top:2px;border-radius:50%;background:color-mix(in srgb,var(--accent) 12%,#fff);color:var(--accent);font-size:13px;font-weight:700}
.pb-grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px}
.pb-cell{position:relative;display:grid;align-content:start;gap:2px;padding:14px 16px;border-radius:14px;background:var(--sh-band)}
.pb-timeline{display:grid;gap:18px;margin:0 0 0 6px;padding:0 0 0 22px;border-left:2px solid var(--sh-line);list-style:none}
.pb-timeline li{position:relative;display:grid;gap:0;padding-right:30px}
.pb-timeline li::before{content:'';position:absolute;top:7px;left:-29px;width:12px;height:12px;border-radius:50%;background:var(--accent);box-shadow:0 0 0 3px #fff}
.pb-when{color:var(--sh-faint);font-size:11px;font-weight:700;letter-spacing:.1em;text-transform:uppercase}
.pb-team{display:grid;grid-template-columns:repeat(auto-fill,minmax(170px,1fr));gap:16px}
.pb-person{position:relative;display:grid;justify-items:center;gap:0;text-align:center}
.pb-avatar{display:grid;place-items:center;width:58px;height:58px;margin-bottom:6px;border-radius:50%;background:color-mix(in srgb,var(--accent) 12%,#fff);color:var(--accent);font-size:18px;font-weight:700}
.pb-quotes{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px}
.pb-quote{position:relative;display:grid;gap:8px;margin:0;padding:16px 18px;border-radius:16px;background:var(--sh-band)}
.pb-quote-text{font-size:15px;font-style:italic;line-height:1.5}
.pb-quote figcaption{display:grid}
.pb-work{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px}
.pb-shot{position:relative;display:grid;align-content:start;gap:4px;margin:0}
.pb-shot img{width:100%;aspect-ratio:4/3;object-fit:cover;border-radius:14px}
.pb-figure{position:relative;display:grid;gap:6px;margin:0}
.pb-figure img{width:100%;max-height:520px;object-fit:cover;border-radius:18px}
.pb-caption{text-align:center;font-size:14px}
`;

const PREVIEW_CSS = `
html{background:#e9ecef}
body{padding:18px 13px 28px}
.ng-sheet{max-width:794px;margin:0 auto;border-radius:6px;box-shadow:0 18px 40px -22px rgba(15,45,70,.45),0 1px 6px rgba(15,45,70,.08)}
.sh-cover{border-radius:0}
`;

const PRINT_CSS = `
@page{size:A4;margin:12mm}
html,body{background:#fff}
.ng-sheet{overflow:visible;--pad:0px}
.sh-cover{margin-bottom:24px;border-radius:14px}
`;
