// Piezas compartidas de la pantalla Negocio: el contexto que abre las hojas,
// el estado de sincronización, el temporizador y el acceso al panel.

import { Chip, ListGroup, Separator, Spinner, useThemeColor } from "heroui-native";
import type { JSX, ReactNode } from "react";
import { createContext, isValidElement, useContext, useMemo, useState } from "react";
import { Image, ScrollView, Text, View } from "react-native";
import Animated, { Easing, FadeIn, LinearTransition } from "react-native-reanimated";

import {
  DropdownSelect,
  FieldBox,
  PillButton,
  PortalIcon,
  ScalePressable,
  SwitchRow,
  TagPill,
  Widget,
  hexWithAlpha,
} from "@/components/PortalUI";
import type { IoniconName } from "@/components/PortalUI";
import { formatAgo } from "@/lib/format";
import { isSvgFile, isVideoFile, useStorageUrl } from "@/lib/negocio-media";
import {
  clockText,
  elapsedMs,
  ngMoney,
  projectName,
  runningEntry,
  taskKey,
} from "@/lib/negocio-calc";
import { useNegocio, useNegocioSync, useTicker } from "@/lib/negocio-store";
import type { NgSection } from "@/lib/negocio-types";
import { hapticTap } from "@/lib/portal-store";
import { openSafeHttpUrl } from "@/lib/safe-url";

// ── Hojas que se abren desde cualquier sección ──

export type NgSheet =
  | { kind: "doc"; id: string }
  | { kind: "proposal"; id: string }
  | {
      kind: "newdoc";
      type: "invoice" | "quote" | "proposal";
      customerId?: string;
      projectId?: string;
      editId?: string;
      /** Paso en el que abre el asistente (4 = guardar y enviar). */
      step?: number;
      /** Solo el paso de enviar: para reenviar un documento ya emitido. */
      sendOnly?: boolean;
      /** El lead del que sale (propuesta o cotización preparada desde su ficha). */
      leadId?: string;
    }
  | { kind: "customer"; id: string }
  | { kind: "customerForm"; id?: string | null }
  | { kind: "catalog"; id?: string | null }
  | { kind: "expense"; id?: string | null; capture?: boolean; pending?: boolean }
  | { kind: "task"; id?: string | null; projectId?: string; status?: string }
  | { kind: "project"; id?: string | null; customerId?: string }
  | { kind: "time"; id?: string | null; projectId?: string; taskId?: string }
  | {
      kind: "lead";
      id?: string | null;
      stage?: string;
      source?: string;
      brandId?: string;
      campaignId?: string;
      postId?: string;
    }
  | { kind: "post"; id?: string | null; date?: string; brandId?: string; campaignId?: string; status?: string }
  | { kind: "campaign"; id?: string | null; brandId?: string }
  | { kind: "brand"; id?: string | null }
  | { kind: "ajustes"; tab: NgAjustesTab }
  | { kind: "pay"; id?: string | null }
  | { kind: "libsection"; id?: string | null }
  | { kind: "space"; id?: string | null; parentId?: string };

/** Las hojas de Mi negocio (las mismas pestañas y apartados que el escritorio). */
export type NgAjustesTab =
  | "perfil"
  | "marca"
  | "facturacion"
  | "formas"
  | "biblioteca"
  | "espacios"
  | "archivos"
  | "conexiones"
  | "copia";

interface NgUi {
  open: (sheet: NgSheet) => void;
  close: () => void;
  goSection: (section: NgSection) => void;
}

const NgUiContext = createContext<NgUi | null>(null);

export function NgUiProvider({
  value,
  children,
}: {
  value: NgUi;
  children: ReactNode;
}): JSX.Element {
  return <NgUiContext.Provider value={value}>{children}</NgUiContext.Provider>;
}

export function useNgUi(): NgUi {
  const ctx = useContext(NgUiContext);
  if (!ctx) throw new Error("useNgUi debe usarse dentro de NgUiProvider");
  return ctx;
}

export const LAYOUT = LinearTransition.duration(200).easing(Easing.out(Easing.cubic));

// ── Estado de sincronización ──

export function NgSyncChip(): JSX.Element {
  const { source, needsLogin, loading } = useNegocio();
  const { syncing, pending, offline, lastSyncAt } = useNegocioSync();
  const warning = useThemeColor("warning");
  const success = useThemeColor("success");
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");

  if (source === "demo") {
    return (
      <Chip size="sm" variant="soft" color="accent" className="px-2 py-0.5">
        <PortalIcon name="sparkles" size={10} color={accent} />
        <Chip.Label className="text-[10.5px] font-semibold">Datos de ejemplo</Chip.Label>
      </Chip>
    );
  }
  if (source !== "live") {
    return (
      <Chip size="sm" variant="soft" color="default" className="px-2 py-0.5">
        <Chip.Label className="text-[10.5px] font-semibold">Sin conectar</Chip.Label>
      </Chip>
    );
  }
  if (needsLogin) {
    return (
      <Chip size="sm" variant="soft" color="warning" className="px-2 py-0.5">
        <PortalIcon name="lock" size={10} color={warning} />
        <Chip.Label className="text-[10.5px] font-semibold">Sesión vencida</Chip.Label>
      </Chip>
    );
  }
  if (offline) {
    return (
      <Chip size="sm" variant="soft" color="warning" className="px-2 py-0.5">
        <PortalIcon name="cloud-slash" size={10} color={warning} />
        <Chip.Label className="text-[10.5px] font-semibold">
          Sin conexión{pending ? ` · ${pending} en cola` : ""}
        </Chip.Label>
      </Chip>
    );
  }
  if (syncing || loading || pending) {
    return (
      <Chip size="sm" variant="soft" color="default" className="px-2 py-0.5">
        <Spinner size="sm" color={muted} />
        <Chip.Label className="text-[10.5px] font-semibold">
          {loading ? "Cargando…" : pending ? `Guardando ${pending}…` : "Guardando…"}
        </Chip.Label>
      </Chip>
    );
  }
  return (
    <Chip size="sm" variant="soft" color="success" className="px-2 py-0.5">
      <PortalIcon name="cloud-check" size={10} color={success} />
      <Chip.Label className="text-[10.5px] font-semibold">
        Al día{lastSyncAt ? ` · ${formatAgo(lastSyncAt)}` : ""}
      </Chip.Label>
    </Chip>
  );
}

// ── Filtros en píldoras ──

export function NgPills<T extends string>({
  items,
  value,
  onChange,
}: {
  items: { id: T; label: string; count?: number }[];
  value: T;
  onChange: (id: T) => void;
}): JSX.Element {
  return (
    <View className="flex-row flex-wrap gap-1.5">
      {items.map((it) => (
        <TagPill
          key={it.id}
          label={typeof it.count === "number" ? `${it.label} · ${it.count}` : it.label}
          active={it.id === value}
          onPress={() => {
            void hapticTap();
            onChange(it.id);
          }}
        />
      ))}
    </View>
  );
}

// ── Cabecera de bloque ──

export function NgBlockTitle({
  title,
  hint,
  action,
}: {
  title: string;
  hint?: string;
  action?: ReactNode;
}): JSX.Element {
  return (
    <View className="flex-row items-end justify-between gap-2 px-1">
      <View className="min-w-0 flex-1">
        <Text className="text-[15px] font-bold tracking-tight text-foreground">{title}</Text>
        {hint ? (
          <Text className="mt-0.5 text-[11.5px] text-muted" numberOfLines={2}>
            {hint}
          </Text>
        ) : null}
      </View>
      {action}
    </View>
  );
}

/** Lista nativa de HeroUI con separadores entre filas (preserva la key del hijo). */
export function NgList({ children }: { children: ReactNode[] }): JSX.Element {
  const rows = children.filter(Boolean);
  return (
    <ListGroup variant="secondary" className="rounded-[20px] border border-border">
      {rows.map((row, i) => {
        const k = isValidElement(row) && row.key != null ? String(row.key) : String(i);
        return (
          <View key={k}>
            {i > 0 ? <Separator className="mx-3.5" /> : null}
            {row}
          </View>
        );
      })}
    </ListGroup>
  );
}

export function NgRow({
  icon,
  color,
  title,
  description,
  right,
  rightSub,
  onPress,
  prefix,
}: {
  icon?: IoniconName;
  color?: string;
  title: string;
  description?: string;
  right?: ReactNode;
  rightSub?: string;
  onPress?: () => void;
  prefix?: ReactNode;
}): JSX.Element {
  const accent = useThemeColor("accent");
  const col = color || accent;
  return (
    <ListGroup.Item
      onPress={
        onPress
          ? () => {
              void hapticTap();
              onPress();
            }
          : undefined
      }
    >
      <ListGroup.ItemPrefix>
        {prefix ??
          (icon ? (
            <View
              style={{ backgroundColor: hexWithAlpha(col, 0.14) }}
              className="h-9 w-9 items-center justify-center rounded-[13px]"
            >
              <PortalIcon name={icon} size={16} color={col} />
            </View>
          ) : null)}
      </ListGroup.ItemPrefix>
      <ListGroup.ItemContent>
        <ListGroup.ItemTitle className="text-[13.5px]" numberOfLines={1}>
          {title}
        </ListGroup.ItemTitle>
        {description ? (
          <ListGroup.ItemDescription className="text-[11.5px]" numberOfLines={1}>
            {description}
          </ListGroup.ItemDescription>
        ) : null}
      </ListGroup.ItemContent>
      {right || rightSub ? (
        <ListGroup.ItemSuffix>
          <View className="items-end gap-1">
            {typeof right === "string" ? (
              <Text className="text-[13px] font-bold text-foreground">{right}</Text>
            ) : (
              right
            )}
            {rightSub ? <Text className="text-[10.5px] text-muted">{rightSub}</Text> : null}
          </View>
        </ListGroup.ItemSuffix>
      ) : null}
    </ListGroup.Item>
  );
}

// ── Temporizador ──

function TimerClockText({
  entry,
  live,
}: {
  entry: NonNullable<ReturnType<typeof runningEntry>>;
  live: boolean;
}): JSX.Element {
  const now = useTicker(live);
  return (
    <Text
      style={{ fontVariant: ["tabular-nums"] }}
      className="text-[20px] font-bold tracking-tight text-foreground"
    >
      {clockText(elapsedMs(entry, now))}
    </Text>
  );
}

export function NgTimerCard({ compact = false }: { compact?: boolean }): JSX.Element | null {
  const { data, pauseTimer, resumeTimer, stopTimer, discardTimer } = useNegocio();
  const ui = useNgUi();
  const accent = useThemeColor("accent");
  const warning = useThemeColor("warning");
  const entry = runningEntry(data);
  const live = Boolean(entry?.resumedAt);

  if (!entry || !data) return null;
  const project = projectName(data, entry.projectId);
  const task = entry.taskId ? data.tasks.find((t) => t.id === entry.taskId) : null;
  const label = task ? `${taskKey(task, data)} · ${task.title}` : entry.note || "Sin tarea";
  const color = live ? accent : warning;

  return (
    <Animated.View entering={FadeIn.duration(180)}>
      <View
        style={{
          borderColor: hexWithAlpha(color, 0.35),
          backgroundColor: hexWithAlpha(color, 0.08),
        }}
        className={`flex-row items-center gap-3 rounded-[22px] border ${compact ? "px-3 py-2.5" : "px-3.5 py-3"}`}
      >
        <View
          style={{ backgroundColor: hexWithAlpha(color, 0.16) }}
          className="h-10 w-10 items-center justify-center rounded-2xl"
        >
          <PortalIcon name={live ? "stopwatch" : "pause"} size={18} color={color} />
        </View>
        <View className="min-w-0 flex-1">
          <Text style={{ color }} className="text-[11px] font-bold uppercase tracking-[0.7px]">
            {live ? "Cronometrando" : "En pausa"}
            {project ? ` · ${project}` : ""}
          </Text>
          <Text className="text-[13px] font-semibold text-foreground" numberOfLines={1}>
            {label}
          </Text>
        </View>
        <TimerClockText entry={entry} live={live} />
      </View>
      {!compact ? (
        <View className="mt-2 flex-row items-center gap-2">
          {live ? (
            <PillButton
              label="Pausar"
              icon="pause"
              size="sm"
              variant="secondary"
              onPress={pauseTimer}
              className="flex-1"
            />
          ) : (
            <PillButton
              label="Reanudar"
              icon="play-fill"
              size="sm"
              variant="secondary"
              onPress={resumeTimer}
              className="flex-1"
            />
          )}
          <PillButton
            label="Detener y guardar"
            icon="stop-fill"
            size="sm"
            onPress={() => {
              const saved = stopTimer();
              if (saved) ui.open({ kind: "time", id: saved.id });
            }}
            className="flex-1"
          />
          <PillButton
            icon="trash-bin"
            size="sm"
            variant="danger-soft"
            accessibilityLabel="Descartar el tiempo cronometrado"
            onPress={discardTimer}
          />
        </View>
      ) : null}
    </Animated.View>
  );
}

/** Arranque rápido del temporizador con proyecto, tarea y nota. */
export function NgTimerStarter(): JSX.Element | null {
  const { data, startTimer } = useNegocio();
  const [projectId, setProjectId] = useState("");
  const [taskId, setTaskId] = useState("");
  const [note, setNote] = useState("");

  const projectOptions = useMemo(
    () =>
      (data?.projects || [])
        .filter((p) => p.status !== "completed")
        .map((p) => ({ id: p.id, label: p.name, description: p.code || undefined })),
    [data?.projects]
  );
  const taskOptions = useMemo(
    () =>
      (data?.tasks || [])
        .filter((t) => t.status !== "done" && (t.projectId || "") === projectId)
        .map((t) => ({
          id: t.id,
          label: t.title || "Sin título",
          description: data ? taskKey(t, data) : undefined,
        })),
    [data, projectId]
  );

  if (!data || runningEntry(data)) return null;

  return (
    <Widget title="Empezar a cronometrar" description="Elige en qué trabajas y dale a iniciar.">
      <View className="gap-3">
        <DropdownSelect
          label="Proyecto"
          placeholder="Sin proyecto"
          options={projectOptions}
          value={projectId}
          allowEmpty
          emptyLabel="Sin proyecto"
          onChange={(id) => {
            setProjectId(id);
            setTaskId("");
          }}
        />
        {taskOptions.length ? (
          <DropdownSelect
            label="Tarea"
            placeholder="Sin tarea"
            options={taskOptions}
            value={taskId}
            allowEmpty
            emptyLabel="Sin tarea"
            onChange={setTaskId}
          />
        ) : null}
        <FieldBox
          label="Nota"
          value={note}
          onChangeText={setNote}
          placeholder="Qué vas a hacer (opcional)"
        />
        <PillButton
          label="Iniciar temporizador"
          icon="play-fill"
          onPress={() => {
            startTimer({ projectId, taskId, note: note.trim() });
            setNote("");
          }}
        />
      </View>
    </Widget>
  );
}

// ── Acceso al panel ──

export function NgConnectPanel(): JSX.Element {
  const { connect, previewDemo, needsLogin, source, rememberedLogin } = useNegocio();
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");
  const [password, setPassword] = useState("");
  const [remember, setRemember] = useState(rememberedLogin);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  async function submit(): Promise<void> {
    setBusy(true);
    setErr(null);
    try {
      await connect(password, remember);
      setPassword("");
    } catch (e) {
      setErr(e instanceof Error ? e.message : "No se pudo entrar.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <Animated.View entering={FadeIn.duration(200)} className="gap-4">
      <Widget>
        <View className="items-center gap-3 py-2">
          <View
            style={{ backgroundColor: hexWithAlpha(accent, 0.14) }}
            className="h-14 w-14 items-center justify-center rounded-[20px]"
          >
            <PortalIcon name={needsLogin ? "lock" : "briefcase"} size={24} color={accent} />
          </View>
          <View className="items-center gap-1">
            <Text className="text-center text-[18px] font-bold tracking-tight text-foreground">
              {needsLogin ? "Vuelve a entrar al panel" : "Conecta tu Negocio"}
            </Text>
            <Text className="max-w-[300px] text-center text-[12.5px] leading-[18px] text-muted">
              {needsLogin
                ? "La sesión del panel caducó. Tus cambios siguen guardados en el teléfono y se envían en cuanto entres."
                : "Facturas, cotizaciones, gastos, proyectos, tareas y horas del panel de schwarckdev.com, en el teléfono."}
            </Text>
          </View>
        </View>
        <View className="gap-3 pt-2">
          <FieldBox
            label="Contraseña del panel"
            value={password}
            onChangeText={(t) => {
              setPassword(t);
              if (err) setErr(null);
            }}
            secureTextEntry
            autoCapitalize="none"
            autoCorrect={false}
            placeholder="La misma de schwarckdev.com/admin"
            returnKeyType="go"
            onSubmitEditing={() => void submit()}
            error={err || undefined}
          />
          <SwitchRow
            label="Recordar en este teléfono"
            description="Se guarda cifrada en el llavero seguro y renueva la sesión sola cada 12 horas."
            value={remember}
            onChange={setRemember}
          />
          <PillButton
            label={needsLogin ? "Entrar de nuevo" : "Conectar"}
            icon="arrow-right"
            isLoading={busy}
            disabled={!password.trim()}
            onPress={() => void submit()}
          />
        </View>
      </Widget>
      {!needsLogin && source !== "demo" ? (
        <ScalePressable
          onPress={() => void previewDemo(true)}
          scaleTo={0.98}
          className="flex-row items-center gap-3 rounded-[22px] border border-border bg-surface-secondary px-4 py-3"
        >
          <PortalIcon name="sparkles" size={16} color={accent} />
          <View className="min-w-0 flex-1">
            <Text className="text-[13px] font-semibold text-foreground">
              Ver con datos de ejemplo
            </Text>
            <Text className="text-[11.5px] text-muted">
              Recorre Negocio sin tocar tus datos reales.
            </Text>
          </View>
          <PortalIcon name="chevron-right" size={14} color={muted} />
        </ScalePressable>
      ) : null}
    </Animated.View>
  );
}

// ── Foto recuperada tras un cierre de la app ──

export function NgPendingPhotoBanner({ onUse }: { onUse: () => void }): JSX.Element | null {
  const { pendingPhoto, takePendingPhoto, available } = useNegocio();
  const accent = useThemeColor("accent");
  if (!pendingPhoto || !available) return null;
  return (
    <Animated.View entering={FadeIn.duration(180)}>
      <View
        style={{
          backgroundColor: hexWithAlpha(accent, 0.08),
          borderColor: hexWithAlpha(accent, 0.3),
        }}
        className="gap-2.5 rounded-[22px] border p-3.5"
      >
        <View className="flex-row items-center gap-2.5">
          <PortalIcon name="camera" size={17} color={accent} />
          <View className="min-w-0 flex-1">
            <Text className="text-[13.5px] font-semibold text-foreground">
              Tienes una foto sin guardar
            </Text>
            <Text className="text-[11.5px] leading-[16px] text-muted">
              El teléfono cerró la app mientras usabas la cámara. Puedes usarla para un gasto.
            </Text>
          </View>
        </View>
        <View className="flex-row gap-2">
          <PillButton
            label="Crear gasto con la foto"
            icon="receipt"
            size="sm"
            className="flex-1"
            onPress={onUse}
          />
          <PillButton
            label="Descartar"
            size="sm"
            variant="ghost"
            onPress={() => void takePendingPhoto()}
          />
        </View>
      </View>
    </Animated.View>
  );
}

// ── Importe con tono ──

export function NgAmount({
  value,
  currency,
  tone = "default",
  size = 13,
}: {
  value: number;
  currency: string;
  tone?: "default" | "success" | "danger" | "muted";
  size?: number;
}): JSX.Element {
  const cls =
    tone === "success"
      ? "text-success"
      : tone === "danger"
        ? "text-danger"
        : tone === "muted"
          ? "text-muted"
          : "text-foreground";
  return (
    <Text style={{ fontSize: size, fontVariant: ["tabular-nums"] }} className={`font-bold ${cls}`}>
      {ngMoney(value, currency)}
    </Text>
  );
}

// ── Imágenes y vídeos de una ficha ──

export interface NgMediaItem {
  id: string;
  /** `storage://…`, `https://…` o `data:…`. */
  url: string;
  type?: string;
  name?: string;
  /** Lo que se lee debajo (si no, el nombre). */
  label?: string;
  /** La que hace de portada o el logo: lleva su marca. */
  main?: boolean;
}

function NgMediaTile({ item, size }: { item: NgMediaItem; size: number }): JSX.Element {
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  const video = isVideoFile(item.type, item.url);
  const uri = useStorageUrl(item.url);
  const [broken, setBroken] = useState(false);
  const label = item.label || item.name || (video ? "Vídeo" : "Imagen");
  const showImage = !!uri && !video && !isSvgFile(item.url) && !broken;
  return (
    <ScalePressable
      onPress={() => {
        void hapticTap();
        if (uri) void openSafeHttpUrl(uri);
      }}
      accessibilityLabel={`Abrir ${label}`}
      style={{ width: size }}
      className="gap-1"
    >
      <View style={{ width: size, height: size }} className="items-center justify-center overflow-hidden rounded-2xl border border-border bg-surface-secondary">
        {showImage ? (
          <Image source={{ uri }} onError={() => setBroken(true)} resizeMode="cover" style={{ width: size, height: size }} />
        ) : (
          <PortalIcon name={video ? "play" : "picture"} size={size * 0.28} color={muted} />
        )}
        {item.main ? <View style={{ backgroundColor: accent }} className="absolute bottom-1.5 right-1.5 h-2.5 w-2.5 rounded-full" /> : null}
      </View>
      <Text numberOfLines={1} className="text-[11px] text-muted">
        {label}
      </Text>
    </ScalePressable>
  );
}

/** Las imágenes y los vídeos de una publicación o de una marca, en una tira que se desliza. Se abren al tocarlos. */
export function NgMediaStrip({ items, size = 84, empty }: { items: NgMediaItem[]; size?: number; empty?: string }): JSX.Element {
  if (!items.length) return <Text className="text-[12px] text-muted">{empty || "Todavía no tiene imágenes ni vídeos."}</Text>;
  return (
    <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={{ gap: 10 }}>
      {items.map((it) => (
        <NgMediaTile key={it.id} item={it} size={size} />
      ))}
    </ScrollView>
  );
}
