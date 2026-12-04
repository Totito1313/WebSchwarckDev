// Enviar un documento de Negocio: el PDF, el mensaje de WhatsApp con su enlace y la
// publicación en la app del cliente (portal_documents) con su aviso.
//
// La publicación hace lo mismo que src/negocio-puente.js del panel (publishDoc): la
// fila de portal_documents lleva el estado, el total y el enlace /documento/#…, y con
// `notify` la función `portal` le manda la notificación al cliente.

import { cacheDirectory, deleteAsync, moveAsync } from "expo-file-system/legacy";
import * as Print from "expo-print";
import * as Sharing from "expo-sharing";
import { Linking } from "react-native";

import { DOC_WORD, docStatus, docTotals, fold, isSignable, ngMoney } from "./negocio-calc";
import { NEGOCIO_ORIGIN } from "./negocio-config";
import { loadPanelImage } from "./negocio-media";
import { DOC_TITLE, sheetHtml, sheetImageUrls } from "./negocio-sheet";
import type { NgDoc, NgDocPub, NgSettings } from "./negocio-types";
import { supabase } from "./supabase";
import type { PortalEntry } from "./types";

// ── Hoja ──

/** El logo del negocio, si es una imagen que la hoja puede pintar. */
export function settingsLogo(settings?: NgSettings | null): string {
  const logo = typeof settings?.logo === "string" ? settings.logo : "";
  return /^data:image\//i.test(logo) || /^https:\/\//i.test(logo) ? logo : "";
}

/** Descarga (con la sesión del panel) las imágenes que usa la hoja. */
export async function loadSheetImages(doc: NgDoc): Promise<Record<string, string>> {
  const out: Record<string, string> = {};
  await Promise.all(
    sheetImageUrls(doc).map(async (url) => {
      const data = await loadPanelImage(url);
      if (data) out[url] = data;
    })
  );
  return out;
}

/** El PDF del documento en la caché del teléfono, con su número como nombre. */
export async function makeDocPdf(doc: NgDoc, settings?: NgSettings | null): Promise<string> {
  const images = await loadSheetImages(doc);
  const html = sheetHtml(doc, { mode: "print", logo: settingsLogo(settings), images });
  // A4 en puntos.
  const { uri } = await Print.printToFileAsync({ html, width: 595, height: 842 });
  const base = (doc.number || `${DOC_TITLE[String(doc.type)] || "Documento"} borrador`).replace(
    /[^\w.-]+/g,
    "-"
  );
  if (!cacheDirectory) return uri;
  const target = `${cacheDirectory}${base}.pdf`;
  try {
    await deleteAsync(target, { idempotent: true });
    await moveAsync({ from: uri, to: target });
    return target;
  } catch {
    return uri;
  }
}

export async function shareDocPdf(uri: string, doc: NgDoc): Promise<void> {
  if (!(await Sharing.isAvailableAsync()))
    throw new Error("Este teléfono no puede compartir archivos.");
  await Sharing.shareAsync(uri, {
    mimeType: "application/pdf",
    UTI: "com.adobe.pdf",
    dialogTitle: `${DOC_WORD[String(doc.type)] || "Documento"} ${doc.number || ""}`.trim(),
  });
}

// ── Enlace y WhatsApp ──

export const docPublicUrl = (doc: NgDoc): string | null =>
  doc.share?.token ? `${NEGOCIO_ORIGIN}/documento/#${doc.share.token}` : null;

/** Solo cifras, con el código de país (Venezuela si el número es local: 0414… → 58414…). */
export function waDigits(phone?: string | null): string {
  const raw = String(phone || "").trim();
  if (!raw) return "";
  let d = raw.replace(/\D/g, "");
  if (!d) return "";
  if (raw.startsWith("+")) return d;
  if (d.startsWith("00")) return d.slice(2);
  if (d.startsWith("0") && d.length === 11) d = `58${d.slice(1)}`;
  return d;
}

const HONORIFIC = /^(dr|dra|sr|sra|srta|lic|licda|ing|arq|abg|prof|profa|don|doña)\.?$/i;

/** El nombre de pila para saludar: «Dra. Paola Méndez» → «Paola». */
export function firstNameOf(name?: string | null): string {
  const words = String(name || "").trim().split(/\s+/).filter(Boolean);
  return words.find((w) => !HONORIFIC.test(w)) || words[0] || "";
}
const firstName = firstNameOf;

/** El mensaje que se manda por WhatsApp: saludo, qué es, cuánto y el enlace. */
export function whatsappMessage(doc: NgDoc, url: string | null): string {
  const word = (DOC_WORD[String(doc.type)] || "documento").toLowerCase();
  const total = ngMoney(docTotals(doc).total, doc.currency || "USD");
  const name = firstName(doc.customer?.name as string | undefined);
  const article =
    doc.type === "invoice" || doc.type === "quote" || doc.type === "proposal" ? "la" : "el";
  const what = `${article} ${word}${doc.number ? ` ${doc.number}` : ""}${doc.type === "proposal" && doc.title ? ` «${doc.title}»` : ""}`;
  const action = isSignable(doc)
    ? "verla, aceptarla y firmarla"
    : doc.type === "invoice"
      ? "verla y pagarla"
      : "verla";
  const lines = [
    `Hola${name ? ` ${name}` : ""}, te envío ${what} por ${total}.`,
    url ? `Puedes ${action} aquí: ${url}` : "",
    doc.type === "invoice" && doc.dueDate
      ? `Vence el ${doc.dueDate.split("-").reverse().join("/")}.`
      : "",
    isSignable(doc) && doc.validUntil
      ? `Es válida hasta el ${doc.validUntil.split("-").reverse().join("/")}.`
      : "",
  ].filter(Boolean);
  return lines.join("\n");
}

export async function openWhatsApp(phone: string | null | undefined, text: string): Promise<void> {
  const digits = waDigits(phone);
  const url = `https://wa.me/${digits}?text=${encodeURIComponent(text)}`;
  await Linking.openURL(url);
}

// ── Portal del cliente ──

/** El portal del cliente de Negocio: enlazado por crm_customer_id (en la demo, por nombre). */
export function portalOfCustomer(
  portals: PortalEntry[],
  doc: NgDoc,
  demo: boolean
): PortalEntry | null {
  const id = doc.customerId || "";
  const linked = id
    ? portals.find((p) => p.client.crm_customer_id === id && !p.client.archived)
    : null;
  if (linked) return linked;
  if (!demo) return null;
  const names = [doc.customer?.name, doc.customer?.company]
    .map((n) => fold(String(n || "")))
    .filter(Boolean);
  return portals.find((p) => !p.client.archived && names.includes(fold(p.client.name))) || null;
}

/** El estado de la hoja, en los de portal_documents (igual que docState del panel). */
export function portalDocState(doc: NgDoc, pub?: NgDocPub | null): string {
  const map: Record<string, string> = {
    pending: "open",
    overdue: "open",
    sent: "open",
    draft: "open",
    partial: "partial",
    paid: "paid",
    issued: "paid",
    void: "void",
    viewed: "viewed",
    accepted: "accepted",
    declined: "declined",
    expired: "expired",
  };
  return map[docStatus(doc, undefined, pub)] || "open";
}

export function portalDocRow(
  doc: NgDoc,
  clientId: string,
  pub?: NgDocPub | null
): Record<string, unknown> {
  const t = docTotals(doc);
  const title = (doc.title || doc.items?.find((it) => it.name)?.name || "").slice(0, 200) || null;
  return {
    client_id: clientId,
    crm_doc_id: doc.id,
    type: doc.type,
    number: doc.number || null,
    title,
    issue_date: doc.issueDate || null,
    due_date:
      (doc.type === "invoice" ? doc.dueDate : isSignable(doc) ? doc.validUntil : "") || null,
    currency: doc.currency || "USD",
    total: t.total,
    paid: doc.type === "receipt" ? t.total : t.paid,
    status: portalDocState(doc, pub),
    url: docPublicUrl(doc),
    locked: Boolean((doc.share as { hasPassword?: boolean } | null | undefined)?.hasPassword),
  };
}

/** Publica (o pone al día) el documento en el portal y le avisa al cliente. */
export async function publishDocToPortal(
  doc: NgDoc,
  clientId: string,
  pub?: NgDocPub | null
): Promise<void> {
  if (!doc.number) throw new Error("Guárdalo primero: necesita número.");
  if (!doc.share?.token) throw new Error("Falta el enlace del documento.");
  const { error } = await supabase
    .from("portal_documents")
    .upsert(
      { ...portalDocRow(doc, clientId, pub), notify: true },
      { onConflict: "client_id,crm_doc_id" }
    );
  if (error) {
    if (/row-level security|permission denied/i.test(error.message))
      throw new Error("Esta cuenta no puede publicar en ese portal.");
    if (/relation .* does not exist|could not find the table|schema cache/i.test(error.message)) {
      throw new Error("Falta aplicar la migración v5 del portal en Supabase.");
    }
    throw new Error(error.message || "No se pudo publicar en su portal.");
  }
}
