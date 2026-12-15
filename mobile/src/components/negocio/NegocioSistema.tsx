// Mi negocio › Espacios, Archivos, Conexiones y Copia de seguridad, como `spaces_view.rs`,
// `archivos_view.rs`, `conexiones_view.rs` y `copia_view.rs` del escritorio. Todo pasa por
// Supabase: los espacios por `crm_spaces` (con la cola del teléfono), los archivos por Storage y
// `crm_files`, las conexiones con las mismas pruebas y funciones, y las copias en el bucket
// `negocio-backups` con el mismo formato (una copia hecha aquí se restaura en el escritorio y al revés).

import * as Clipboard from "expo-clipboard";
import * as DocumentPicker from "expo-document-picker";
import type { JSX } from "react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { ActivityIndicator, ScrollView, Text, View } from "react-native";

import {
  ChipGroup,
  DropdownSelect,
  EmptyCard,
  FieldBox,
  FormSection,
  Hoja,
  NumberStepper,
  PillButton,
  PortalIcon,
  ScalePressable,
  SearchBar,
  SwitchRow,
  Tone,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { useToast } from "@/components/PortalToast";
import { formatShortDate } from "@/lib/format";
import {
  BACKUP_COLS,
  BACKUP_KIND_LABEL,
  PATRICIO_GROUP,
  SPACE_COLORS,
  SPACE_SWATCHES,
  backupAutoOn,
  backupKeep,
  billingProfileFor,
  customerWithSpaceBilling,
  childSpace,
  cleanBackup,
  plural,
  spaceHex,
  spaceKeyFrom,
  spaceOf,
  spacePath,
  spaceProblem,
  spaceTree,
  spaceUsage,
  withDescendants,
} from "@/lib/negocio-ajustes";
import type { Obj } from "@/lib/negocio-ajustes";
import { NG_CURRENCY_CODES, durationText, parseAmount } from "@/lib/negocio-calc";
import { NEGOCIO_ORIGIN } from "@/lib/negocio-config";
import { useNegocio } from "@/lib/negocio-store";
import { currentBackupHash, deviceDbId, listRemoteBackups, uploadBackup } from "@/lib/negocio-backup";
import type { RemoteBackup } from "@/lib/negocio-backup";
import { genCrmId, listNgFiles, signStorage, sizeText } from "@/lib/negocio-storage";
import type { NgFileRow } from "@/lib/negocio-storage";
import type { NgCol, NgData, NgItem, NgSettings, NgSpace } from "@/lib/negocio-types";
import { hapticSuccess } from "@/lib/portal-store";
import { openSafeHttpUrl } from "@/lib/safe-url";
import { SUPABASE_KEY, SUPABASE_URL, supabase } from "@/lib/supabase";

import { NgList, NgRow, useNgUi } from "./NegocioKit";

function Missing({ onClose }: { onClose: () => void }): JSX.Element {
  return (
    <Hoja open onClose={onClose} title="Negocio">
      <EmptyCard icon="cloud-slash" title="Sin datos del Negocio" description="Conecta tu Negocio para usar este apartado." />
    </Hoja>
  );
}

/* ── Espacios ── */

function SpaceBadge({ space, size = 34 }: { space: NgSpace; size?: number }): JSX.Element {
  const hex = spaceHex(space.color);
  return (
    <View style={{ width: size, height: size, backgroundColor: hexWithAlpha(hex, 0.16) }} className="items-center justify-center rounded-[11px]">
      <Text style={{ color: hex, fontSize: size * 0.32 }} className="font-bold">
        {space.key || "?"}
      </Text>
    </View>
  );
}

export function EspaciosHoja(): JSX.Element {
  const ui = useNgUi();
  const { data } = useNegocio();
  const [archived, setArchived] = useState(false);
  if (!data) return <Missing onClose={ui.close} />;
  const tree = spaceTree(data.spaces, archived);
  const nArchived = data.spaces.filter((s) => s.archived).length;

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Mi negocio"
      title="Espacios"
      subtitle="Dónde se trabaja: cada proyecto, tarea y documento va en uno"
      footer={
        <View className="w-full flex-row">
          <View className="flex-1" />
          <PillButton label="Nuevo espacio" icon="plus" size="sm" onPress={() => ui.open({ kind: "space" })} />
        </View>
      }
    >
      {nArchived ? <SwitchRow label={`Ver los archivados (${nArchived})`} value={archived} onChange={setArchived} /> : null}
      {tree.length ? (
        <NgList>
          {tree.map(({ space, depth }) => {
            const u = spaceUsage(data, space.id);
            const tags = [
              space.group ? space.group : "",
              space.invoicing === false ? "sin facturación" : "",
              space.internal ? "interno" : "",
              space.archived ? "archivado" : "",
            ].filter(Boolean);
            return (
              <NgRow
                key={space.id}
                prefix={
                  <View className="flex-row items-center" style={{ paddingLeft: depth * 14 }}>
                    <SpaceBadge space={space} />
                  </View>
                }
                title={space.name || space.key}
                description={[
                  plural(u.projects, "proyecto", "proyectos"),
                  plural(u.openTasks, "tarea abierta", "tareas abiertas"),
                  u.minutes ? `${durationText(u.minutes)} este mes` : "",
                  ...tags,
                ]
                  .filter(Boolean)
                  .join(" · ")}
                onPress={() => ui.open({ kind: "space", id: space.id })}
              />
            );
          })}
        </NgList>
      ) : (
        <EmptyCard icon="folder" title="Aún sin espacios" description="Crea uno por frente de trabajo (un cliente grande, una empresa, el estudio) para ver cada uno por separado." />
      )}
    </Hoja>
  );
}

/** Lo que guarda su espacio en sus datos (`spaceId`), por colección. */
const SPACED: NgCol[] = ["projects", "tasks", "time", "docs", "expenses", "leads", "campaigns", "posts", "pages", "brands"];

export function SpaceHoja({ id, parentId }: { id?: string | null; parentId?: string }): JSX.Element {
  const ui = useNgUi();
  const { data, put, remove } = useNegocio();
  const { toast } = useToast();
  const existing = id ? data?.spaces.find((s) => s.id === id) || null : null;
  const parent = parentId ? data?.spaces.find((s) => s.id === parentId) || null : null;
  const [sp, setSp] = useState<NgSpace>(() => existing ?? (parent ? childSpace(parent, genCrmId("sp")) : { id: genCrmId("sp"), key: "", name: "", color: "blue", invoicing: true, currency: data?.settings.currency || "USD" }));
  const [keyTouched, setKeyTouched] = useState(Boolean(existing));
  const [rate, setRate] = useState(existing?.rate != null ? String(existing.rate) : "");
  const [budget, setBudget] = useState(existing?.monthlyBudget ? String(existing.monthlyBudget) : "");
  const [moveTo, setMoveTo] = useState("");
  const [err, setErr] = useState<string | null>(null);
  // Los datos fiscales con los que factura este espacio (los guarda su cliente, como el escritorio).
  const [fiscal, setFiscal] = useState(() => {
    const c = existing?.customerId ? data?.customers.find((x) => x.id === existing.customerId) : null;
    const b = existing && c ? billingProfileFor(existing, c) : null;
    return { legalName: b?.legalName || "", taxId: b?.taxId || "", address: b?.address || "", email: b?.email || "" };
  });
  if (!data) return <Missing onClose={ui.close} />;
  if (id && !existing) return <Missing onClose={ui.close} />;
  const back = () => ui.open({ kind: "ajustes", tab: "espacios" });
  const others = data.spaces.filter((s) => s.id !== sp.id);
  const takenKeys = others.map((s) => s.key);
  const invalidParents = existing ? withDescendants(data.spaces, existing.id) : [sp.id];
  const usage = existing ? spaceUsage(data, existing.id) : null;
  const hasStuff = Boolean(
    existing &&
      (SPACED.some((col) => (data[col] as unknown as object[]).some((x) => spaceOf(x) === existing.id)) || data.spaces.some((s) => s.parentId === existing.id)),
  );

  function change(patch: Partial<NgSpace>): void {
    setSp((prev) => {
      const next = { ...prev, ...patch };
      if (!keyTouched && patch.name !== undefined) next.key = spaceKeyFrom(patch.name, takenKeys);
      return next;
    });
    setErr(null);
  }

  function save(): void {
    if (!data) return;
    const next: NgSpace = {
      ...sp,
      key: sp.key.trim().toUpperCase(),
      name: sp.name.trim(),
      group: (sp.group || "").trim(),
      rate: rate.trim() ? parseAmount(rate) : null,
      monthlyBudget: budget.trim() ? parseAmount(budget) : 0,
      createdAt: sp.createdAt || new Date().toISOString(),
    };
    const problem = spaceProblem(next, data.spaces);
    if (problem) {
      setErr(problem);
      return;
    }
    put("spaces", next);
    const customer = next.customerId ? data.customers.find((c) => c.id === next.customerId) : null;
    if (customer) {
      const updated = customerWithSpaceBilling(customer as unknown as Obj, next, fiscal, genCrmId("bp"));
      if (updated) put("customers", updated as unknown as NgItem);
    }
    void hapticSuccess();
    toast.show({ label: existing ? "Espacio guardado." : `Espacio ${next.key} creado.`, variant: "success" });
    back();
  }

  function setArchived(on: boolean): void {
    if (!existing) return;
    put("spaces", { ...existing, archived: on });
    toast.show({ label: on ? `${existing.key} archivado: no sale en los menús.` : `${existing.key} recuperado.`, variant: "success" });
    back();
  }

  function removeSpace(): void {
    if (!data || !existing) return;
    const target = moveTo || "";
    // Lo que tenía pasa al espacio elegido; sus subdivisiones suben un nivel.
    for (const col of SPACED) {
      for (const x of data[col] as unknown as NgItem[]) {
        if (spaceOf(x) !== existing.id) continue;
        const next = { ...(x as unknown as Obj) };
        if (target) next.spaceId = target;
        else delete next.spaceId;
        put(col, next as unknown as NgItem);
      }
    }
    for (const child of data.spaces.filter((s) => s.parentId === existing.id)) put("spaces", { ...child, parentId: existing.parentId || "" });
    remove("spaces", existing.id);
    toast.show({ label: `${existing.key} quitado.`, variant: "success" });
    back();
  }

  return (
    <Hoja
      open
      onClose={back}
      eyebrow={existing ? spacePath(data.spaces, existing.id) || "Espacio" : parent ? `Dentro de ${parent.key}` : "Nuevo espacio"}
      title={sp.name.trim() || "Espacio"}
      subtitle={usage ? `${plural(usage.projects, "proyecto", "proyectos")} · ${plural(usage.openTasks, "tarea abierta", "tareas abiertas")} · ${plural(usage.docs, "documento", "documentos")}` : "Un frente de trabajo por encima de los proyectos"}
      footer={
        <View className="w-full flex-row items-center gap-2">
          {existing ? (
            <PillButton
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              accessibilityLabel="Quitar espacio"
              onPress={() =>
                confirmAction({
                  title: `¿Quitar ${existing.key}?`,
                  message: hasStuff
                    ? moveTo
                      ? `Lo que tiene pasa a ${data.spaces.find((s) => s.id === moveTo)?.key || "otro espacio"}.`
                      : "Lo que tiene se queda sin espacio. Elige antes otro en «Pasar lo que tiene a»."
                    : "No tiene nada dentro.",
                  confirmLabel: "Quitar",
                  destructive: true,
                  onConfirm: removeSpace,
                })
              }
            />
          ) : null}
          {existing ? (
            <PillButton label={existing.archived ? "Recuperar" : "Archivar"} icon={existing.archived ? "arrow-rotate-right" : "box"} size="sm" variant="secondary" onPress={() => setArchived(!existing.archived)} />
          ) : null}
          <View className="flex-1" />
          <PillButton label="Guardar" icon="check" size="sm" onPress={save} />
        </View>
      }
    >
      <FieldBox label="Nombre" required value={sp.name} onChangeText={(v) => change({ name: v })} placeholder="Global Talent Connections" maxLength={120} error={err || undefined} />
      <FieldBox
        label="Clave"
        value={sp.key}
        onChangeText={(v) => {
          setKeyTouched(true);
          change({ key: v.toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 4) });
        }}
        placeholder="GTC"
        hint="De 2 a 4 letras o números. Sale delante de cada tarea y proyecto."
        autoCapitalize="characters"
        maxLength={4}
      />
      <ChipGroup
        label="Color"
        options={SPACE_COLORS.map((c, i) => ({ id: c, label: ["Azul", "Verde", "Turquesa", "Ámbar", "Morado", "Rosa", "Naranja", "Gris"][i], color: SPACE_SWATCHES[i] }))}
        value={sp.color || "gray"}
        onChange={(v) => change({ color: String(v) })}
      />
      <FieldBox label="Grupo" value={sp.group || ""} onChangeText={(v) => change({ group: v })} placeholder={PATRICIO_GROUP} hint="Para ver varios espacios juntos. Vacío: sin grupo." maxLength={80} />
      <DropdownSelect
        label="Dentro de"
        options={others.filter((s) => !invalidParents.includes(s.id)).map((s) => ({ id: s.id, label: `${s.key} · ${s.name}`, color: spaceHex(s.color) }))}
        value={sp.parentId || ""}
        onChange={(v) => change({ parentId: v })}
        allowEmpty
        emptyLabel="Primer nivel"
        placeholder="Primer nivel"
      />

      <FormSection title="Facturación" />
      <SwitchRow label="Se factura desde la app" description="Apágalo si aquí solo van tareas y horas." value={sp.invoicing !== false} onChange={(v) => change({ invoicing: v })} />
      <SwitchRow label="Trabajo del estudio" description="Productos y proyectos internos." value={sp.internal === true} onChange={(v) => change({ internal: v })} />
      <ChipGroup label="Moneda" options={NG_CURRENCY_CODES.map((k) => ({ id: k, label: k }))} value={sp.currency || data.settings.currency || "USD"} onChange={(v) => change({ currency: String(v) })} />
      <FieldBox label="Tarifa por hora" value={rate} onChangeText={setRate} keyboardType="decimal-pad" placeholder={String(data.settings.hourlyRate || "")} hint="Vacía: la general." />
      <FieldBox label="Presupuesto de gasto al mes" value={budget} onChangeText={setBudget} keyboardType="decimal-pad" placeholder="0" />
      <DropdownSelect
        label="Cliente al que se factura"
        options={data.customers.map((c) => ({ id: c.id, label: c.name || c.company || "Cliente" }))}
        value={sp.customerId || ""}
        onChange={(v) => change({ customerId: v })}
        allowEmpty
        emptyLabel="Ninguno"
        placeholder="Ninguno"
      />
      {sp.customerId ? (
        <View className="gap-3 rounded-2xl border border-border p-3">
          <Text className="text-[12.5px] font-semibold text-foreground">Datos fiscales de este espacio</Text>
          <Text className="-mt-2 text-[11px] text-muted">
            Para un cliente que factura con varias empresas. Vacíos: se usan los del cliente. Las facturas nuevas de este espacio salen con ellos.
          </Text>
          <FieldBox label="Razón social" value={fiscal.legalName} onChangeText={(v) => setFiscal({ ...fiscal, legalName: v })} maxLength={200} />
          <FieldBox label="RIF o NIF" value={fiscal.taxId} onChangeText={(v) => setFiscal({ ...fiscal, taxId: v })} autoCapitalize="characters" maxLength={40} />
          <FieldBox label="Dirección fiscal" value={fiscal.address} onChangeText={(v) => setFiscal({ ...fiscal, address: v })} multiline maxLength={600} />
          <FieldBox label="Correo de facturación" value={fiscal.email} onChangeText={(v) => setFiscal({ ...fiscal, email: v })} keyboardType="email-address" autoCapitalize="none" maxLength={200} />
        </View>
      ) : null}

      {existing ? (
        <>
          <FormSection title="Más" />
          {!existing.archived ? (
            <PillButton label="Añadir una subdivisión" icon="plus" size="sm" variant="secondary" onPress={() => ui.open({ kind: "space", parentId: existing.id })} />
          ) : null}
          {hasStuff ? (
            <DropdownSelect
              label="Pasar lo que tiene a (al quitarlo)"
              options={others.filter((s) => !withDescendants(data.spaces, existing.id).includes(s.id)).map((s) => ({ id: s.id, label: `${s.key} · ${s.name}` }))}
              value={moveTo}
              onChange={setMoveTo}
              allowEmpty
              emptyLabel="Sin espacio"
              placeholder="Sin espacio"
            />
          ) : null}
        </>
      ) : null}
    </Hoja>
  );
}

/* ── Archivos ── */

const FILE_VIEWS: { id: string; label: string; kinds: string[] }[] = [
  { id: "all", label: "Todo", kinds: [] },
  { id: "receipts", label: "Recibos", kinds: ["receipt"] },
  { id: "brand", label: "Marca", kinds: ["logo", "brand_asset"] },
  { id: "media", label: "Fotos e imágenes", kinds: ["photo", "page_asset", "portal_asset"] },
  { id: "docs", label: "Documentos", kinds: ["doc_pdf", "attachment", "export"] },
  { id: "backups", label: "Copias", kinds: ["backup"] },
];

const KIND_LABEL: Record<string, string> = {
  receipt: "Recibo",
  photo: "Foto",
  logo: "Logo",
  brand_asset: "De la marca",
  page_asset: "De una página",
  portal_asset: "Del portal",
  attachment: "Adjunto",
  doc_pdf: "PDF de un documento",
  export: "Exportable",
  backup: "Copia",
  other: "Otro",
};

function fileIcon(mime: string): IoniconName {
  if (mime.startsWith("image/")) return "picture";
  if (mime === "application/pdf") return "file-text";
  if (mime === "application/json") return "arrow-down-to-line";
  if (mime.startsWith("video/")) return "circle-play";
  return "file";
}

export function ArchivosHoja(): JSX.Element {
  const ui = useNgUi();
  const { toast } = useToast();
  const [rows, setRows] = useState<NgFileRow[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [view, setView] = useState("all");
  const [q, setQ] = useState("");

  const fetchRows = useCallback(() => {
    listNgFiles()
      .then((r) => {
        setErr(null);
        setRows(r);
      })
      .catch((e: unknown) => setErr(e instanceof Error ? e.message : "No se pudieron leer los archivos."));
  }, []);
  const load = () => {
    setErr(null);
    setRows(null);
    fetchRows();
  };
  useEffect(() => {
    fetchRows();
  }, [fetchRows]);

  const shown = useMemo(() => {
    const kinds = FILE_VIEWS.find((v) => v.id === view)?.kinds || [];
    const needle = q.trim().toLowerCase();
    return (rows || []).filter((r) => (!kinds.length || kinds.includes(r.kind)) && (!needle || `${r.name} ${r.path}`.toLowerCase().includes(needle)));
  }, [rows, view, q]);
  const total = (rows || []).reduce((s, r) => s + (Number(r.size_bytes) || 0), 0);

  async function open(r: NgFileRow, copy: boolean): Promise<void> {
    const url = await signStorage(r.bucket, r.path);
    if (!url) {
      toast.show({ label: "No se pudo abrir: revisa tu conexión.", variant: "danger" });
      return;
    }
    if (copy) {
      await Clipboard.setStringAsync(url);
      toast.show({ label: "Enlace copiado (vale una hora).", variant: "success" });
    } else if (!(await openSafeHttpUrl(url))) {
      toast.show({ label: "No se pudo abrir el archivo.", variant: "danger" });
    }
  }

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Mi negocio"
      title="Archivos"
      subtitle={rows ? `${plural(rows.length, "archivo", "archivos")} · ${sizeText(total)} en Supabase` : "Lo que la app guarda en Supabase"}
      footer={
        <View className="w-full flex-row">
          <View className="flex-1" />
          <PillButton label="Actualizar" icon="arrows-rotate-right" size="sm" variant="secondary" onPress={load} />
        </View>
      }
    >
      <ChipGroup options={FILE_VIEWS.map((v) => ({ id: v.id, label: v.label }))} value={view} onChange={(v) => setView(String(v))} />
      <SearchBar value={q} onChangeText={setQ} placeholder="Buscar archivo…" />
      {err ? (
        <EmptyCard icon="cloud-slash" title="No se pudieron leer" description={err} action={<PillButton label="Reintentar" size="sm" onPress={load} />} />
      ) : !rows ? (
        <View className="items-center py-8">
          <ActivityIndicator />
        </View>
      ) : shown.length ? (
        <NgList>
          {shown.map((r) => (
            <NgRow
              key={r.id}
              icon={fileIcon(r.mime)}
              color={r.kind === "receipt" ? "#ff3b30" : r.kind === "backup" ? "#f97316" : "#0097b2"}
              title={r.name || r.path.split("/").pop() || "Archivo"}
              description={[KIND_LABEL[r.kind] || "Archivo", sizeText(Number(r.size_bytes) || 0), formatShortDate(r.created_at)].join(" · ")}
              onPress={() => void open(r, false)}
              right={<PillButton icon="link" size="sm" variant="ghost" accessibilityLabel="Copiar enlace" onPress={() => void open(r, true)} />}
            />
          ))}
        </NgList>
      ) : (
        <EmptyCard icon="files" title={q || view !== "all" ? "Sin resultados" : "Aún sin archivos"} description="Los recibos, logos, fotos y copias que subas desde el teléfono o el escritorio salen aquí." />
      )}
    </Hoja>
  );
}

/* ── Conexiones ── */

interface Probe {
  ok: boolean;
  ms: number;
  text: string;
}

const PROBE_TIMEOUT = 8000;

async function probe(url: string, init: RequestInit, strict: boolean): Promise<Probe> {
  const start = Date.now();
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), PROBE_TIMEOUT);
  try {
    const res = await fetch(url, { ...init, signal: ctrl.signal });
    const ms = Date.now() - start;
    const ok = strict ? res.ok : res.status < 500;
    if (!ok) return { ok, ms, text: res.status === 401 || res.status === 403 ? "Sin permiso: vuelve a iniciar sesión" : `Responde con error ${res.status}` };
    return { ok, ms, text: ms >= 1500 ? `Lenta: ${(ms / 1000).toFixed(1).replace(".", ",")} s` : `Responde en ${ms} ms` };
  } catch {
    const ms = Date.now() - start;
    return { ok: false, ms, text: ms >= PROBE_TIMEOUT - 50 ? "No contesta (más de 8 s)" : "Sin conexión: revisa tu internet" };
  } finally {
    clearTimeout(timer);
  }
}

/** Las funciones de Supabase de las que depende la app (las mismas que mira el escritorio). */
const FUNCTIONS: [string, string][] = [
  ["negocio-mcp", "El conector MCP y lo que le dejes tocar"],
  ["negocio-api", "Las aplicaciones que conectas con una llave"],
  ["portal-mcp", "El conector MCP de cada portal"],
  ["public-doc", "La página pública de cada documento"],
  ["portal", "La app de tus clientes"],
];

/** Los permisos que se pueden dar hoy, como `api_keys::SCOPES` del escritorio (sin `borrar`, que va aparte). */
const MARKETING_SCOPES = [
  "publicaciones:leer",
  "publicaciones:escribir",
  "publicaciones:publicar",
  "resultados:escribir",
  "campanas:leer",
  "campanas:escribir",
  "marcas:leer",
  "marcas:escribir",
  "archivos:escribir",
];

/** Ventas: clientes, leads, catálogo, documentos y cobros. */
const VENTAS_SCOPES = [
  "clientes:leer",
  "clientes:escribir",
  "leads:leer",
  "leads:escribir",
  "catalogo:leer",
  "catalogo:escribir",
  "documentos:leer",
  "documentos:escribir",
  "documentos:emitir",
  "cobros:escribir",
];

/** Trabajo, Páginas y Dinero. */
const TRABAJO_SCOPES = ["trabajo:leer", "trabajo:escribir", "paginas:leer", "paginas:escribir", "gastos:leer", "gastos:escribir"];
/** Mi negocio, los espacios, los archivos y el portal de clientes. */
const NEGOCIO_SCOPES = ["ajustes:leer", "ajustes:escribir", "espacios:leer", "espacios:escribir", "archivos:leer", "archivos:escribir", "portal:leer", "portal:escribir"];
const ALL_SCOPES = [...new Set([...MARKETING_SCOPES, ...VENTAS_SCOPES, ...TRABAJO_SCOPES, ...NEGOCIO_SCOPES])];

/** Los mismos conjuntos que `api_keys::PRESETS` del escritorio. */
const API_PRESETS: { id: string; label: string; scopes: string[] }[] = [
  { id: "marketing", label: "Todo Marketing", scopes: MARKETING_SCOPES },
  { id: "ventas", label: "Todo Ventas", scopes: VENTAS_SCOPES },
  { id: "trabajo", label: "Trabajo y Dinero", scopes: TRABAJO_SCOPES },
  { id: "negocio", label: "Mi negocio y portal", scopes: NEGOCIO_SCOPES },
  { id: "todo", label: "Todo", scopes: ALL_SCOPES },
  { id: "read", label: "Solo leer", scopes: ALL_SCOPES.filter((x) => x.endsWith(":leer")) },
  { id: "plan", label: "Cargar el calendario", scopes: ["publicaciones:leer", "campanas:leer", "marcas:leer", "publicaciones:escribir"] },
  {
    id: "publish",
    label: "Publicar y medir",
    scopes: ["publicaciones:leer", "campanas:leer", "marcas:leer", "publicaciones:escribir", "publicaciones:publicar", "resultados:escribir"],
  },
];

interface ApiKeyRow {
  id: string;
  name: string;
  prefix: string;
  scopes: string[];
  created_at: string;
  last_used_at: string | null;
}

function scopesText(scopes: string[]): string {
  const out: string[] = [];
  for (const [res, label] of [
    ["publicaciones", "Publicaciones"],
    ["campanas", "Campañas"],
    ["marcas", "Marcas"],
    ["resultados", "Resultados"],
    ["clientes", "Clientes"],
    ["leads", "Leads"],
    ["catalogo", "Catálogo"],
    ["documentos", "Documentos"],
    ["cobros", "Cobros"],
    ["trabajo", "Trabajo"],
    ["paginas", "Páginas"],
    ["gastos", "Gastos"],
    ["ajustes", "Mi negocio"],
    ["espacios", "Espacios"],
    ["archivos", "Archivos"],
    ["portal", "Portal"],
  ]) {
    const verbs = [
      ["leer", "leer"],
      ["escribir", res === "resultados" || res === "cobros" ? "apuntar" : res === "archivos" ? "subir" : "escribir"],
      ["publicar", "publicar"],
      ["emitir", "emitir"],
    ]
      .filter(([v]) => scopes.includes(`${res}:${v}`))
      .map(([, t]) => t);
    if (verbs.length) out.push(`${label}: ${verbs.length > 1 ? `${verbs.slice(0, -1).join(", ")} y ${verbs[verbs.length - 1]}` : verbs[0]}`);
  }
  if (scopes.includes("borrar")) out.push("Borrar si se lo pides");
  return out.join(" · ");
}

function ProbeRow({ label, description, p }: { label: string; description?: string; p: Probe | null }): JSX.Element {
  const color = !p ? "#8e8e93" : !p.ok ? "#ff3b30" : p.ms >= 1500 ? "#ff9f0a" : "#34c759";
  return (
    <NgRow
      icon={!p ? "clock" : p.ok ? "circle-check" : "circle-xmark"}
      color={color}
      title={label}
      description={[p ? p.text : "Probando…", description].filter(Boolean).join(" · ")}
    />
  );
}

export function ConexionesHoja(): JSX.Element {
  const ui = useNgUi();
  const { toast } = useToast();
  const [server, setServer] = useState<Probe | null>(null);
  const [database, setDatabase] = useState<Probe | null>(null);
  const [web, setWeb] = useState<Probe | null>(null);
  const [fns, setFns] = useState<Record<string, Probe>>({});
  const [mcp, setMcp] = useState<{ created_at?: string; last_used_at?: string | null } | null | undefined>(undefined);
  const [keys, setKeys] = useState<ApiKeyRow[] | null>(null);
  const [shown, setShown] = useState<{ label: string; value: string; key?: string } | null>(null);
  const [keyName, setKeyName] = useState("");
  const [preset, setPreset] = useState("marketing");
  const [canDelete, setCanDelete] = useState(false);
  const [busy, setBusy] = useState(false);

  const probeAll = useCallback(() => {
    void probe(`${SUPABASE_URL}/auth/v1/health`, { headers: { apikey: SUPABASE_KEY } }, true).then(setServer);
    void probe(NEGOCIO_ORIGIN, {}, false).then(setWeb);
    for (const [name] of FUNCTIONS) {
      void probe(`${SUPABASE_URL}/functions/v1/${name}`, { method: "OPTIONS" }, false).then((p) => setFns((prev) => ({ ...prev, [name]: p })));
    }
    const start = Date.now();
    void (async () => {
      const { error } = await supabase.from("crm_settings").select("id").limit(1);
      const ms = Date.now() - start;
      const denied = error && (error.code === "42501" || /permission|jwt/i.test(error.message || ""));
      const failed = denied ? "Sin permiso: entra con la cuenta del estudio" : error ? "No se pudo leer: revisa tu conexión" : "";
      setDatabase(error ? { ok: false, ms, text: failed } : { ok: true, ms, text: ms >= 1500 ? `Lenta: ${(ms / 1000).toFixed(1).replace(".", ",")} s` : `Responde en ${ms} ms` });
    })();
    void (async () => {
      const { data, error } = await supabase.rpc("negocio_mcp_status");
      setMcp(error ? null : data && typeof data === "object" ? (data as { created_at?: string; last_used_at?: string | null }) : null);
    })();
    void (async () => {
      const { data, error } = await supabase.rpc("negocio_api_list");
      setKeys(error || !Array.isArray(data) ? [] : (data as ApiKeyRow[]));
    })();
  }, []);
  const run = () => {
    setServer(null);
    setDatabase(null);
    setWeb(null);
    setFns({});
    setMcp(undefined);
    setKeys(null);
    probeAll();
  };
  useEffect(() => {
    probeAll();
  }, [probeAll]);

  const probes = [server, database, web, ...FUNCTIONS.map(([n]) => fns[n] || null)];
  const done = probes.filter(Boolean) as Probe[];

  async function issueMcp(): Promise<void> {
    setBusy(true);
    const { data, error } = await supabase.rpc("negocio_mcp_issue");
    setBusy(false);
    if (error || typeof data !== "string" || !data) {
      toast.show({ label: error?.message || "La base no devolvió la dirección.", variant: "danger" });
      return;
    }
    setShown({ label: "La dirección MCP (solo se ve ahora)", value: `${SUPABASE_URL}/functions/v1/negocio-mcp/${data}` });
    run();
  }

  async function issueKey(): Promise<void> {
    const name = keyName.trim();
    if (!name) {
      toast.show({ label: "Ponle un nombre a la conexión (la app que la usará).", variant: "warning" });
      return;
    }
    setBusy(true);
    const scopes = [...(API_PRESETS.find((p) => p.id === preset)?.scopes || []), ...(canDelete ? ["borrar"] : [])];
    const { data, error } = await supabase.rpc("negocio_api_issue", { p_name: name, p_scopes: scopes });
    setBusy(false);
    const token = (data as { token?: string } | null)?.token || "";
    if (error || !token.startsWith("nk_")) {
      toast.show({ label: error?.message || "La base no devolvió la llave.", variant: "danger" });
      return;
    }
    setKeyName("");
    setCanDelete(false);
    setShown({ label: `La conexión «${name}» (solo se ve ahora). Pega la dirección como conector personalizado (MCP).`, value: `${SUPABASE_URL}/functions/v1/negocio-mcp/${token}`, key: token });
    run();
  }

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Mi negocio"
      title="Conexiones"
      subtitle={done.length === probes.length ? `${done.filter((p) => p.ok).length} de ${probes.length} van bien` : "Probando todo…"}
      footer={
        <View className="w-full flex-row">
          <View className="flex-1" />
          <PillButton label="Volver a probar" icon="arrows-rotate-right" size="sm" variant="secondary" onPress={run} />
        </View>
      }
    >
      {shown ? (
        <View className="gap-2 rounded-2xl border border-accent p-3">
          <Text className="text-[12px] font-semibold text-foreground">{shown.label}</Text>
          <Text selectable className="text-[12px] text-muted">
            {shown.value}
          </Text>
          <View className="flex-row flex-wrap gap-2">
            <PillButton
              label={shown.key ? "Copiar dirección MCP" : "Copiar"}
              icon="copy"
              size="sm"
              onPress={() => {
                void Clipboard.setStringAsync(shown.value);
                toast.show({ label: "Copiado.", variant: "success" });
              }}
            />
            {shown.key ? (
              <PillButton
                label="Copiar llave de la API"
                size="sm"
                variant="secondary"
                onPress={() => {
                  void Clipboard.setStringAsync(shown.key || "");
                  toast.show({ label: "Llave copiada.", variant: "success" });
                }}
              />
            ) : null}
            <PillButton label="Listo" size="sm" variant="ghost" onPress={() => setShown(null)} />
          </View>
        </View>
      ) : null}

      <FormSection title="Servicios" />
      <NgList>
        {[
          <ProbeRow key="srv" label="Servidor de Supabase" p={server} />,
          <ProbeRow key="db" label="Tu base de datos" description="Con tu sesión" p={database} />,
          <ProbeRow key="web" label="La web" description="schwarckdev.com" p={web} />,
          ...FUNCTIONS.map(([n, d]) => <ProbeRow key={n} label={n} description={d} p={fns[n] || null} />),
        ]}
      </NgList>

      <FormSection title="Conector MCP (dirección de antes)" />
      <View className="gap-2 rounded-2xl border border-border p-3">
        <Text className="text-[12.5px] text-foreground">
          {mcp === undefined
            ? "Mirando…"
            : mcp && mcp.created_at
              ? `Conectado desde ${formatShortDate(mcp.created_at)}${mcp.last_used_at ? ` · se usó el ${formatShortDate(mcp.last_used_at)}` : " · aún sin usar"}`
              : "Sin dirección: es la de antes, para todo Marketing. Para dar otros permisos, crea una conexión abajo."}
        </Text>
        <View className="flex-row flex-wrap gap-2">
          <PillButton label={mcp?.created_at ? "Cambiar la dirección" : "Crear la dirección"} icon="key" size="sm" variant="secondary" isLoading={busy} onPress={() => void issueMcp()} />
          {mcp?.created_at ? (
            <PillButton
              label="Quitar"
              icon="trash-bin"
              size="sm"
              variant="danger-soft"
              onPress={() =>
                confirmAction({
                  title: "¿Quitar la dirección MCP?",
                  message: "El conector dejará de ver tu Negocio hasta que crees otra.",
                  confirmLabel: "Quitar",
                  destructive: true,
                  onConfirm: async () => {
                    const { error } = await supabase.rpc("negocio_mcp_revoke");
                    toast.show({ label: error ? error.message : "Dirección quitada.", variant: error ? "danger" : "success" });
                    run();
                  },
                })
              }
            />
          ) : null}
        </View>
      </View>

      <FormSection title="Conexiones MCP y API" />
      {keys === null ? (
        <ActivityIndicator />
      ) : keys.length ? (
        <NgList>
          {keys.map((k) => (
            <NgRow
              key={k.id}
              icon="key"
              color="#0071bc"
              title={`${k.name} · ${k.prefix}…`}
              description={[scopesText(k.scopes || []), k.last_used_at ? `usada el ${formatShortDate(k.last_used_at)}` : "aún sin usar"].filter(Boolean).join(" · ")}
              right={
                <PillButton
                  icon="trash-bin"
                  size="sm"
                  variant="ghost"
                  accessibilityLabel="Quitar la conexión"
                  onPress={() =>
                    confirmAction({
                      title: `¿Quitar la conexión «${k.name}»?`,
                      message: "La aplicación que la usa deja de entrar al momento.",
                      confirmLabel: "Quitar",
                      destructive: true,
                      onConfirm: async () => {
                        const { error } = await supabase.rpc("negocio_api_revoke", { p_id: k.id });
                        toast.show({ label: error ? error.message : "Conexión quitada.", variant: error ? "danger" : "success" });
                        run();
                      },
                    })
                  }
                />
              }
            />
          ))}
        </NgList>
      ) : (
        <Text className="text-[12px] text-muted">Ninguna conexión. Crea una por cada aplicación que conectes: la misma sirve para el conector MCP y para la API.</Text>
      )}
      <FieldBox label="Nueva conexión" value={keyName} onChangeText={setKeyName} placeholder="Conector del estudio" maxLength={60} />
      <ChipGroup options={API_PRESETS.map((p) => ({ id: p.id, label: p.label }))} value={preset} onChange={(v) => setPreset(String(v))} />
      <SwitchRow label="Puede borrar si se lo pides" description="Siempre te pide confirmarlo, y lo que quita se puede recuperar." value={canDelete} onChange={setCanDelete} />
      <PillButton label="Crear la conexión" icon="plus" size="sm" variant="secondary" isLoading={busy} onPress={() => void issueKey()} />
    </Hoja>
  );
}

/* ── Copia de seguridad ── */

export function CopiaHoja(): JSX.Element {
  const ui = useNgUi();
  const { data, put, remove, putSettings } = useNegocio();
  const { toast } = useToast();
  const [list, setList] = useState<RemoteBackup[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const load = useCallback(() => {
    listRemoteBackups()
      .then(setList)
      .catch(() => setList([]));
  }, []);
  useEffect(() => {
    load();
  }, [load]);

  const current = useMemo(() => (data ? currentBackupHash(data) : ""), [data]);
  if (!data) return <Missing onClose={ui.close} />;

  const backupNow = (kind: "manual" | "restore") => uploadBackup(data, kind);
  const backupCfg = (patch: Record<string, unknown>) =>
    putSettings({ ...data.settings, backup: { ...(data.settings.backup && typeof data.settings.backup === "object" ? data.settings.backup : {}), ...patch } });

  async function doBackup(): Promise<void> {
    setBusy("make");
    try {
      await backupNow("manual");
      void hapticSuccess();
      toast.show({ label: "Copia guardada en Supabase.", variant: "success" });
      load();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo hacer la copia.", variant: "danger" });
    } finally {
      setBusy(null);
    }
  }

  /** Deja Negocio como en la copia: lo que no está en ella se borra; lo demás se escribe tal cual. */
  async function restore(copy: Obj): Promise<void> {
    if (!data) return;
    setBusy("restore");
    try {
      await backupNow("restore");
      for (const [col] of BACKUP_COLS) {
        const next = (Array.isArray(copy[col]) ? copy[col] : []) as NgItem[];
        const keep = new Set(next.map((x) => x.id));
        for (const old of data[col] as NgItem[]) if (!keep.has(old.id)) remove(col as NgCol, old.id);
        for (const item of next) put(col as NgCol, item);
      }
      if (copy.settings && typeof copy.settings === "object") putSettings({ ...(copy.settings as NgSettings), updatedAt: new Date().toISOString() });
      void hapticSuccess();
      toast.show({ label: "Copia restaurada. Lo de antes quedó guardado en otra copia.", variant: "success" });
      load();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo restaurar.", variant: "danger" });
    } finally {
      setBusy(null);
    }
  }

  function askRestore(copy: Obj, from: string): void {
    const counts = BACKUP_COLS.map(([col, one, many]) => [Array.isArray(copy[col]) ? (copy[col] as unknown[]).length : 0, one, many] as const)
      .filter(([n]) => n > 0)
      .slice(0, 4)
      .map(([n, one, many]) => plural(n, one, many))
      .join(", ");
    confirmAction({
      title: `¿Restaurar la copia ${from}?`,
      message: `Tu Negocio queda como en ella (${counts || "vacía"}). Lo que no está en la copia se borra, también en el escritorio. Antes se guarda una copia de lo que hay ahora.`,
      confirmLabel: "Restaurar",
      destructive: true,
      onConfirm: () => restore(copy),
    });
  }

  async function restoreRemote(b: RemoteBackup): Promise<void> {
    setBusy(b.row.id);
    try {
      const url = await signStorage(b.row.bucket, b.row.path);
      if (!url) throw new Error("No se pudo bajar la copia.");
      const res = await fetch(url);
      if (!res.ok) throw new Error("No se pudo bajar la copia.");
      askRestore(cleanBackup(await res.json()), `del ${formatShortDate(b.meta.at)}`);
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo leer la copia.", variant: "danger" });
    } finally {
      setBusy(null);
    }
  }

  async function restoreFile(): Promise<void> {
    try {
      const res = await DocumentPicker.getDocumentAsync({ type: ["application/json", "*/*"], copyToCacheDirectory: true, multiple: false });
      if (res.canceled || !res.assets?.length) return;
      const text = await (await fetch(res.assets[0].uri)).text();
      askRestore(cleanBackup(JSON.parse(text)), `«${res.assets[0].name}»`);
    } catch (e) {
      toast.show({ label: e instanceof Error && e.message.includes("copia") ? e.message : "Ese archivo no es una copia de Negocio.", variant: "danger" });
    }
  }

  const latest = list?.[0];
  const upToDate = Boolean(latest && latest.meta.hash === current);

  return (
    <Hoja
      open
      onClose={ui.close}
      eyebrow="Mi negocio"
      title="Copia de seguridad"
      subtitle="Todo tu Negocio en un archivo, guardado en Supabase"
      footer={
        <View className="w-full flex-row items-center gap-2">
          <PillButton label="Restaurar de un archivo" icon="arrow-up-from-line" size="sm" variant="ghost" onPress={() => void restoreFile()} />
          <View className="flex-1" />
          <PillButton label="Hacer copia" icon="arrow-down-to-line" size="sm" isLoading={busy === "make"} onPress={() => void doBackup()} />
        </View>
      }
    >
      <View className="flex-row items-center gap-3 rounded-2xl border border-border p-3">
        <PortalIcon name={upToDate ? "cloud-check" : "triangle-exclamation"} size={22} color={upToDate ? "#34c759" : "#ff9f0a"} />
        <View className="flex-1">
          <Text className="text-[13.5px] font-bold text-foreground">{upToDate ? "Al día" : latest ? "Hay cambios sin copia" : "Aún sin copias"}</Text>
          <Text className="text-[11.5px] text-muted">
            {latest ? `La última: ${formatShortDate(latest.meta.at)} · ${BACKUP_KIND_LABEL[latest.meta.kind] || "Copia"}` : "Haz una ahora: se guarda en Supabase y se restaura aquí o en el escritorio."}
          </Text>
        </View>
      </View>
      <SwitchRow
        label="Copias automáticas"
        description="Una al día al abrir el Negocio, si algo cambió. El escritorio hace la suya."
        value={backupAutoOn(data.settings)}
        onChange={(v) => backupCfg({ auto: v })}
      />
      {backupAutoOn(data.settings) ? (
        <NumberStepper
          label="Cuántas automáticas se guardan"
          value={backupKeep(data.settings)}
          onChange={(n) => backupCfg({ keep: n })}
          min={3}
          max={60}
          formatValue={(n) => `Las últimas ${n}`}
        />
      ) : null}
      <Text className="text-[11.5px] text-muted">
        {BACKUP_COLS.filter(([col]) => (data[col] as unknown[]).length)
          .map(([col, one, many]) => plural((data[col] as unknown[]).length, one, many))
          .join(" · ")}
      </Text>

      <FormSection title="Historial" />
      {list === null ? (
        <ActivityIndicator />
      ) : list.length ? (
        <NgList>
          {list.slice(0, 40).map((b) => (
            <NgRow
              key={b.row.id}
              icon="arrow-down-to-line"
              color={b.meta.kind === "restore" ? "#ff9f0a" : b.meta.kind === "auto" ? "#0097b2" : "#34c759"}
              title={`${formatShortDate(b.meta.at)} · ${new Date(b.meta.at).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" })}`}
              description={[
                BACKUP_KIND_LABEL[b.meta.kind] || "Copia",
                sizeText(Number(b.meta.bytes) || Number(b.row.size_bytes) || 0),
                plural(b.meta.counts?.docs || 0, "documento", "documentos"),
                b.meta.db === deviceDbId() ? "de este teléfono" : "",
              ]
                .filter(Boolean)
                .join(" · ")}
              right={
                busy === b.row.id ? (
                  <ActivityIndicator />
                ) : b.meta.hash === current ? (
                  <Tone label="Igual que ahora" tone="success" />
                ) : (
                  <PillButton label="Restaurar" size="sm" variant="ghost" onPress={() => void restoreRemote(b)} />
                )
              }
            />
          ))}
        </NgList>
      ) : (
        <EmptyCard icon="arrow-down-to-line" title="Aún sin copias" description="Las del escritorio y las de este teléfono salen aquí." />
      )}
      {busy === "restore" ? (
        <View className="flex-row items-center gap-2">
          <ActivityIndicator />
          <Text className="text-[12px] text-muted">Restaurando…</Text>
        </View>
      ) : null}
    </Hoja>
  );
}

/** El selector de espacio de un proyecto (como el del escritorio). */
export function SpacePicker({ data, value, onChange }: { data: NgData; value: string; onChange: (id: string) => void }): JSX.Element | null {
  const tree = spaceTree(data.spaces, false);
  if (!tree.length) return null;
  return (
    <DropdownSelect
      label="Espacio"
      options={tree.map(({ space, depth }) => ({ id: space.id, label: `${"  ".repeat(depth)}${space.key} · ${space.name}`, color: spaceHex(space.color) }))}
      value={value}
      onChange={onChange}
      allowEmpty
      emptyLabel="Sin espacio"
      placeholder="Sin espacio"
    />
  );
}

/** La etiqueta del espacio de una fila («PBR»), o nada. */
export function SpaceChip({ data, id }: { data: NgData; id: string }): JSX.Element | null {
  const s = id ? data.spaces.find((x) => x.id === id) : null;
  if (!s) return null;
  const hex = spaceHex(s.color);
  return (
    <ScalePressable disabled className="rounded-full px-2 py-0.5" style={{ backgroundColor: hexWithAlpha(hex, 0.14) }}>
      <Text style={{ color: hex }} className="text-[10.5px] font-bold">
        {s.key}
      </Text>
    </ScalePressable>
  );
}


/** El espacio a la vista si sigue existiendo y no está archivado; si no, todos. */
export function activeSpaceFilter(data: NgData | null, id: string): string {
  if (!id || !data) return "";
  return data.spaces.some((s) => s.id === id && !s.archived) ? id : "";
}

/**
 * La barra de espacios del Negocio (como la del escritorio): «Todos» y cada espacio con su clave y
 * su color. Con uno elegido, las secciones enseñan solo lo suyo y lo nuevo nace en él.
 */
export function SpaceFilterBar({ data }: { data: NgData }): JSX.Element | null {
  const { spaceFilter, setSpaceFilter } = useNegocio();
  const tree = spaceTree(data.spaces, false);
  if (!tree.length) return null;
  const active = activeSpaceFilter(data, spaceFilter);
  const chip = (id: string, label: string, hex: string) => {
    const on = active === id;
    return (
      <ScalePressable
        key={id || "all"}
        onPress={() => setSpaceFilter(id)}
        scaleTo={0.95}
        accessibilityLabel={id ? `Ver solo ${label}` : "Ver todos los espacios"}
        style={on ? { backgroundColor: hexWithAlpha(hex, 0.18), borderColor: hexWithAlpha(hex, 0.5) } : undefined}
        className={`flex-row items-center gap-1.5 rounded-full border px-3 py-1.5 ${on ? "" : "border-border bg-surface-secondary"}`}
      >
        {id ? <View style={{ backgroundColor: hex }} className="h-2 w-2 rounded-full" /> : <PortalIcon name="layout-cells-large" size={11} color={hex} />}
        <Text style={on ? { color: hex } : undefined} className={`text-[12px] font-semibold ${on ? "" : "text-foreground"}`}>
          {label}
        </Text>
      </ScalePressable>
    );
  };
  return (
    <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={{ gap: 6, paddingRight: 8 }}>
      {chip("", "Todos", "#0097b2")}
      {tree.map(({ space }) => chip(space.id, space.key || space.name, spaceHex(space.color)))}
    </ScrollView>
  );
}
