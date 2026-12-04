// Gestión de Portales, Usuarios, 22 Permisos, Conector Claude MCP y QR desde el móvil (F2).
// Espejo ergonómico de src/ui/negocio/screens/PortalAdmin.jsx dentro de Negocio móvil.

import * as Clipboard from "expo-clipboard";
import { useRouter } from "expo-router";
import { Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Share, Text, View } from "react-native";
import Svg, { Path } from "react-native-svg";
import { encode } from "uqr";

import { HojaPresence } from "@/components/HojaPresence";
import { useToast } from "@/components/PortalToast";
import {
  ChipGroup,
  DropdownSelect,
  EmptyCard,
  FieldBox,
  FormCard,
  Hoja,
  KpiGrid,
  PillButton,
  PortalIcon,
  ScalePressable,
  SearchBar,
  Segment,
  SwitchRow,
  Tone,
  Widget,
  confirmAction,
  hexWithAlpha,
} from "@/components/PortalUI";
import { formatAgo } from "@/lib/format";
import { fold, initials } from "@/lib/negocio-calc";
import type { NgData } from "@/lib/negocio-types";
import {
  ADMIN_PRESETS,
  PERM_GROUPS,
  PORTAL_APP_ORIGIN_URL,
  PORTAL_COLORS,
  PORTAL_ROLES,
  buildCredentialsMessage,
  changedPermsCount,
  createAdminPortal,
  createAdminUser,
  deleteAdminPortal,
  deleteAdminUser,
  fetchAdminSnapshot,
  generatePortalMagicLink,
  getPortalMcpStatus,
  hiddenToPerms,
  invitePortalMember,
  issuePortalMcpKey,
  removePortalMember,
  resetAdminUserPassword,
  revokePortalMcpKey,
  setAdminUserStudio,
  updateAdminPortal,
  updatePortalMember,
} from "@/lib/portal-admin";
import type { AdminAuthUser, AdminSnapshot, McpStatus } from "@/lib/portal-admin";
import { permDefault } from "@/lib/portal-perms";
import type { PortalPermKey } from "@/lib/portal-perms";
import { hapticSuccess, hapticTap, usePortal } from "@/lib/portal-store";
import type { PortalClient, PortalMember } from "@/lib/types";

import { NgList, NgRow } from "./NegocioKit";

// ── QR Nativo SVG (sin salir a servicios externos, usa uqr) ──

function NativeQr({ value, size = 196 }: { value: string; size?: number }): JSX.Element {
  const { d, grid } = useMemo(() => {
    const encoded = encode(value, { ecc: "M", border: 2 });
    let path = "";
    encoded.data.forEach((row, y) => {
      row.forEach((on, x) => {
        if (on) path += `M${x} ${y}h1v1h-1z`;
      });
    });
    return { d: path, grid: encoded.size };
  }, [value]);

  return (
    <View className="items-center justify-center rounded-3xl bg-white p-3.5 shadow-sm">
      <Svg width={size} height={size} viewBox={`0 0 ${grid} ${grid}`}>
        <Path d={d} fill="#111111" />
      </Svg>
    </View>
  );
}

function CredentialsBox({
  email,
  password,
  name,
  portalName,
  onDismiss,
}: {
  email: string;
  password: string;
  name?: string | null;
  portalName?: string | null;
  onDismiss?: () => void;
}): JSX.Element {
  const { toast } = useToast();
  const msg = buildCredentialsMessage({ name, email, password, portalName });
  return (
    <FormCard title="Datos de acceso (solo se muestran una vez)" icon="key">
      <View className="gap-1 rounded-2xl bg-surface-secondary p-3">
        <Text className="text-[12px] text-muted">
          Correo: <Text className="font-semibold text-foreground">{email}</Text>
        </Text>
        <Text className="text-[12px] text-muted">
          Contraseña: <Text className="font-bold text-foreground">{password}</Text>
        </Text>
      </View>
      <View className="flex-row flex-wrap gap-2">
        <PillButton
          label="Copiar mensaje"
          icon="copy"
          size="sm"
          onPress={async () => {
            await Clipboard.setStringAsync(msg);
            void hapticSuccess();
            toast.show({ label: "Mensaje y credenciales copiados.", variant: "success" });
          }}
        />
        <PillButton
          label="Compartir"
          icon="arrow-shape-turn-up-right"
          size="sm"
          variant="secondary"
          onPress={() => void Share.share({ message: msg })}
        />
        {onDismiss ? (
          <PillButton label="Ocultar" size="sm" variant="ghost" onPress={onDismiss} />
        ) : null}
      </View>
    </FormCard>
  );
}

// ── Hoja de administración de un portal ──

function PortalAdminHoja({
  portal,
  members,
  data,
  live,
  onClose,
  onReload,
}: {
  portal: PortalClient;
  members: PortalMember[];
  data: NgData;
  live: boolean;
  onClose: () => void;
  onReload: () => Promise<void>;
}): JSX.Element {
  const router = useRouter();
  const { selectPortal, refresh: refreshPortal } = usePortal();
  const { toast } = useToast();
  const muted = useThemeColor("muted");

  const [tab, setTab] = useState<"datos" | "permisos" | "personas" | "mcp">("datos");
  const [busy, setBusy] = useState(false);

  // Datos e identidad
  const [name, setName] = useState(portal.name);
  const [industry, setIndustry] = useState(portal.industry || "");
  const [accentHex, setAccentHex] = useState(portal.accent || PORTAL_COLORS[0]);
  const [welcome, setWelcome] = useState(portal.welcome || "");
  const [crmCustomerId, setCrmCustomerId] = useState(portal.crm_customer_id || "");

  // 22 Permisos
  const [permGroup, setPermGroup] = useState(PERM_GROUPS[0].id);
  const [permsDraft, setPermsDraft] = useState<Record<string, boolean>>(() => ({
    ...hiddenToPerms(portal.hidden),
    ...(portal.perms || {}),
  }));

  // Invitar persona al portal
  const [invEmail, setInvEmail] = useState("");
  const [invName, setInvName] = useState("");
  const [invRole, setInvRole] = useState<"owner" | "member" | "viewer">("owner");
  const [creds, setCreds] = useState<{ email: string; password: string; name?: string } | null>(null);
  const [editingMember, setEditingMember] = useState<PortalMember | null>(null);

  // MCP
  const [mcpLoaded, setMcpLoaded] = useState(false);
  const [mcpStatus, setMcpStatus] = useState<McpStatus | null>(null);
  const [mcpUrl, setMcpUrl] = useState<string | null>(null);

  useEffect(() => {
    if (tab !== "mcp" || mcpLoaded || !live) return;
    let alive = true;
    void getPortalMcpStatus(portal.id)
      .then((st) => {
        if (alive) {
          setMcpStatus(st);
          setMcpLoaded(true);
        }
      })
      .catch(() => {
        if (alive) setMcpLoaded(true);
      });
    return () => {
      alive = false;
    };
  }, [tab, mcpLoaded, live, portal.id]);

  const portalUrl = `${PORTAL_APP_ORIGIN_URL}?p=${portal.id}`;
  const permAllowed = (key: PortalPermKey): boolean =>
    key in permsDraft ? permsDraft[key] === true : permDefault(key);

  async function saveDetails(): Promise<void> {
    if (!name.trim()) {
      toast.show({ label: "Escribe el nombre del portal.", variant: "warning" });
      return;
    }
    if (!live) {
      toast.show({ label: "Conecta con tu cuenta del estudio para guardar cambios reales.", variant: "default" });
      return;
    }
    setBusy(true);
    try {
      await updateAdminPortal(portal.id, {
        name: name.trim(),
        industry: industry.trim() || null,
        accent: accentHex,
        welcome: welcome.trim() || null,
        crm_customer_id: crmCustomerId || null,
      });
      await onReload();
      void refreshPortal().catch(() => {});
      void hapticSuccess();
      toast.show({ label: "Portal actualizado.", variant: "success" });
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo guardar.", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  async function savePerms(): Promise<void> {
    if (!live) {
      toast.show({ label: "Solo disponible con sesión en vivo.", variant: "default" });
      return;
    }
    setBusy(true);
    try {
      await updateAdminPortal(portal.id, { perms: permsDraft, hidden: [] });
      await onReload();
      void hapticSuccess();
      toast.show({ label: "Permisos guardados.", variant: "success" });
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se guardaron los permisos.", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  async function handleInvite(): Promise<void> {
    const mail = invEmail.trim().toLowerCase();
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(mail)) {
      toast.show({ label: "Escribe un correo válido.", variant: "warning" });
      return;
    }
    if (!live) {
      toast.show({ label: "Invitar usuarios requiere sesión en vivo.", variant: "default" });
      return;
    }
    setBusy(true);
    try {
      const res = await invitePortalMember({
        client_id: portal.id,
        email: mail,
        name: invName.trim(),
        role: invRole,
      });
      setInvEmail("");
      setInvName("");
      if (res.password) {
        setCreds({ email: mail, password: res.password, name: invName.trim() });
        toast.show({ label: "Cuenta creada y añadida al portal.", variant: "success" });
      } else {
        toast.show({ label: `${mail} ya tenía cuenta: acceso concedido.`, variant: "success" });
      }
      await onReload();
      void hapticSuccess();
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo invitar.", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  const activeGroup = PERM_GROUPS.find((g) => g.id === permGroup) || PERM_GROUPS[0];

  return (
    <Hoja
      open
      onClose={onClose}
      eyebrow={portal.archived ? "Portal archivado" : "Portal del cliente"}
      title={portal.name}
      subtitle={`${members.length} ${members.length === 1 ? "persona" : "personas"} con acceso`}
      footer={
        <View className="w-full flex-row items-center justify-between gap-2">
          <PillButton
            label="Abrir portal"
            icon="arrow-up-right-from-square"
            size="sm"
            variant="secondary"
            onPress={async () => {
              await selectPortal(portal.id);
              onClose();
              router.push("/");
            }}
          />
          {tab === "datos" ? (
            <PillButton label="Guardar datos" icon="check" size="sm" isLoading={busy} onPress={() => void saveDetails()} />
          ) : tab === "permisos" ? (
            <PillButton label="Guardar permisos" icon="check" size="sm" isLoading={busy} onPress={() => void savePerms()} />
          ) : (
            <PillButton label="Listo" size="sm" onPress={onClose} />
          )}
        </View>
      }
    >
      <Segment
        items={[
          { id: "datos", label: "Datos" },
          { id: "permisos", label: "Permisos" },
          { id: "personas", label: `Personas (${members.length})` },
          { id: "mcp", label: "MCP / QR" },
        ]}
        value={tab}
        onChange={(v) => setTab(v as typeof tab)}
      />

      {tab === "datos" ? (
        <>
          <FormCard title="Identidad y vínculo" icon="palette">
            <FieldBox label="Nombre del portal" value={name} onChangeText={setName} maxLength={120} />
            <FieldBox
              label="Sector (opcional)"
              value={industry}
              onChangeText={setIndustry}
              placeholder="Restaurante, tienda, salud…"
              maxLength={80}
            />
            <View className="gap-1.5">
              <Text className="text-[12px] font-semibold text-muted">Color principal</Text>
              <View className="flex-row flex-wrap gap-2">
                {PORTAL_COLORS.map((hex) => {
                  const on = accentHex.toLowerCase() === hex.toLowerCase();
                  return (
                    <ScalePressable
                      key={hex}
                      onPress={() => setAccentHex(hex)}
                      scaleTo={0.9}
                      style={{
                        backgroundColor: hex,
                        borderWidth: on ? 3 : 0,
                        borderColor: "#ffffff",
                      }}
                      className="h-8 w-8 items-center justify-center rounded-full"
                    >
                      {on ? <PortalIcon name="check" size={13} color="#ffffff" /> : null}
                    </ScalePressable>
                  );
                })}
              </View>
            </View>
            <DropdownSelect
              label="Cliente en Negocio"
              placeholder="Sin vincular"
              allowEmpty
              emptyLabel="Sin vincular"
              options={data.customers.map((c) => ({
                id: c.id,
                label: c.company || c.name,
                description: c.company ? c.name : c.email,
              }))}
              value={crmCustomerId}
              onChange={setCrmCustomerId}
            />
            <FieldBox
              label="Mensaje de bienvenida"
              value={welcome}
              onChangeText={setWelcome}
              multiline
              maxLength={1000}
              placeholder="Aquí verás cada avance de tu proyecto…"
            />
          </FormCard>

          {live ? (
            <FormCard title="Estado del portal" icon="ellipsis">
              <View className="flex-row flex-wrap gap-2">
                <PillButton
                  label={portal.archived ? "Reactivar portal" : "Archivar portal"}
                  icon="folder"
                  size="sm"
                  variant="secondary"
                  disabled={busy}
                  onPress={async () => {
                    setBusy(true);
                    try {
                      await updateAdminPortal(portal.id, { archived: !portal.archived });
                      await onReload();
                      void refreshPortal().catch(() => {});
                      toast.show({
                        label: portal.archived ? "Portal reactivado." : "Portal archivado.",
                        variant: "success",
                      });
                    } catch (e) {
                      toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                    } finally {
                      setBusy(false);
                    }
                  }}
                />
                <PillButton
                  label="Eliminar portal"
                  icon="trash-bin"
                  size="sm"
                  variant="danger-soft"
                  disabled={busy}
                  onPress={() =>
                    confirmAction({
                      title: `¿Eliminar «${portal.name}»?`,
                      message: "Se borra con todo lo publicado, recibido y sus accesos. No se puede deshacer.",
                      confirmLabel: "Eliminar todo",
                      onConfirm: async () => {
                        setBusy(true);
                        try {
                          await deleteAdminPortal(portal.id);
                          await onReload();
                          void refreshPortal().catch(() => {});
                          toast.show({ label: "Portal eliminado.", variant: "default" });
                          onClose();
                        } catch (e) {
                          toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                        } finally {
                          setBusy(false);
                        }
                      },
                    })
                  }
                />
              </View>
            </FormCard>
          ) : null}
        </>
      ) : tab === "permisos" ? (
        <>
          <FormCard title="Atajos rápidos" icon="sparkles">
            <View className="flex-row flex-wrap gap-2">
              {ADMIN_PRESETS.map((pr) => (
                <PillButton
                  key={pr.id}
                  label={pr.label}
                  size="sm"
                  variant="secondary"
                  onPress={() => {
                    void hapticTap();
                    setPermsDraft(pr.build());
                  }}
                />
              ))}
            </View>
            <Text className="text-[11.5px] text-muted">
              Se aplica a nivel de base de datos (RLS): lo apagado no se muestra ni se permite escribir.
            </Text>
          </FormCard>

          <Segment
            items={PERM_GROUPS.map((g) => ({ id: g.id, label: g.title }))}
            value={permGroup}
            onChange={setPermGroup}
          />

          <FormCard title={`${activeGroup.title} (${activeGroup.items.filter((it) => permAllowed(it.key)).length}/${activeGroup.items.length})`} icon="key">
            <View className="flex-row justify-end gap-2">
              <PillButton
                label="Encender todo"
                size="sm"
                variant="ghost"
                onPress={() => {
                  const patch: Record<string, boolean> = {};
                  for (const it of activeGroup.items) patch[it.key] = true;
                  setPermsDraft((prev) => ({ ...prev, ...patch }));
                }}
              />
              <PillButton
                label="Apagar todo"
                size="sm"
                variant="ghost"
                onPress={() => {
                  const patch: Record<string, boolean> = {};
                  for (const it of activeGroup.items) patch[it.key] = false;
                  setPermsDraft((prev) => ({ ...prev, ...patch }));
                }}
              />
            </View>
            {activeGroup.items.map((it) => (
              <SwitchRow
                key={it.key}
                label={it.label}
                description={it.description}
                value={permAllowed(it.key)}
                onChange={(on) => setPermsDraft((prev) => ({ ...prev, [it.key]: on }))}
              />
            ))}
          </FormCard>
        </>
      ) : tab === "personas" ? (
        <>
          {creds ? (
            <CredentialsBox
              email={creds.email}
              password={creds.password}
              name={creds.name}
              portalName={portal.name}
              onDismiss={() => setCreds(null)}
            />
          ) : null}

          <FormCard title="Invitar persona al portal" icon="plus">
            <FieldBox
              label="Correo"
              value={invEmail}
              onChangeText={setInvEmail}
              placeholder="persona@empresa.com"
              keyboardType="email-address"
              autoCapitalize="none"
            />
            <FieldBox
              label="Nombre (opcional)"
              value={invName}
              onChangeText={setInvName}
              placeholder="Nombre y apellido"
            />
            <ChipGroup
              label="Rol"
              options={PORTAL_ROLES.map((r) => ({ id: r.id, label: r.label }))}
              value={invRole}
              onChange={(v) => setInvRole(v as "owner" | "member" | "viewer")}
            />
            <PillButton
              label="Invitar y generar acceso"
              icon="paper-plane"
              size="sm"
              isLoading={busy}
              onPress={() => void handleInvite()}
            />
          </FormCard>

          {editingMember ? (
            <FormCard title={`Editando a ${editingMember.name || editingMember.email}`} icon="person">
              <ChipGroup
                label="Rol en este portal"
                options={PORTAL_ROLES.map((r) => ({ id: r.id, label: r.label }))}
                value={editingMember.role || "member"}
                onChange={async (v) => {
                  if (!live) return;
                  setBusy(true);
                  try {
                    await updatePortalMember(portal.id, editingMember.user_id, {
                      role: v as "owner" | "member" | "viewer",
                    });
                    setEditingMember({ ...editingMember, role: String(v) });
                    await onReload();
                    toast.show({ label: "Rol actualizado.", variant: "success" });
                  } catch (e) {
                    toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                  } finally {
                    setBusy(false);
                  }
                }}
              />
              <View className="flex-row flex-wrap gap-2">
                <PillButton
                  label="Enlace mágico"
                  icon="link"
                  size="sm"
                  variant="secondary"
                  disabled={busy || !live}
                  onPress={async () => {
                    try {
                      const link = await generatePortalMagicLink(editingMember.email);
                      await Clipboard.setStringAsync(link);
                      toast.show({ label: "Enlace de acceso (1 h) copiado.", variant: "success" });
                    } catch (e) {
                      toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                    }
                  }}
                />
                <PillButton
                  label="Nueva contraseña"
                  icon="key"
                  size="sm"
                  variant="secondary"
                  disabled={busy || !live}
                  onPress={async () => {
                    try {
                      const pass = await resetAdminUserPassword(editingMember.user_id);
                      setCreds({
                        email: editingMember.email,
                        password: pass,
                        name: editingMember.name || undefined,
                      });
                    } catch (e) {
                      toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                    }
                  }}
                />
                <PillButton
                  label="Quitar del portal"
                  icon="trash-bin"
                  size="sm"
                  variant="danger-soft"
                  disabled={busy || !live}
                  onPress={() =>
                    confirmAction({
                      title: "¿Quitar de este portal?",
                      message: `${editingMember.email} dejará de ver ${portal.name}.`,
                      onConfirm: async () => {
                        await removePortalMember(portal.id, editingMember.user_id);
                        setEditingMember(null);
                        await onReload();
                        toast.show({ label: "Acceso retirado.", variant: "default" });
                      },
                    })
                  }
                />
                <PillButton label="Cerrar" size="sm" variant="ghost" onPress={() => setEditingMember(null)} />
              </View>
            </FormCard>
          ) : null}

          <View className="gap-2">
            <Text className="px-1 text-[11px] font-bold uppercase tracking-[0.8px] text-muted">
              Personas con acceso ({members.length})
            </Text>
            {members.length ? (
              <NgList>
                {members.map((m) => {
                  const roleLabel = PORTAL_ROLES.find((r) => r.id === m.role)?.label || "Equipo";
                  return (
                    <NgRow
                      key={m.user_id}
                      icon="person"
                      title={m.name || m.email}
                      description={`${m.email} · ${roleLabel}`}
                      onPress={() => setEditingMember(m)}
                      right={<PortalIcon name="chevron-right" size={14} color={muted} />}
                    />
                  );
                })}
              </NgList>
            ) : (
              <EmptyCard
                icon="persons"
                title="Nadie invitado todavía"
                description="Usa el formulario de arriba para crear el primer acceso."
              />
            )}
          </View>
        </>
      ) : (
        <>
          <FormCard title="Conector Claude MCP" icon="sparkles">
            <Text className="text-[12.5px] text-muted">
              {mcpStatus
                ? `Conectado${mcpStatus.last_used_at ? ` · último uso ${formatAgo(mcpStatus.last_used_at)}` : " · aún sin usar"}.`
                : "Permite que Claude cargue calendarios, tareas y avances directo a este portal."}
            </Text>
            {mcpUrl ? (
              <View className="gap-2 rounded-2xl bg-surface-secondary p-3">
                <Text className="text-[11px] font-semibold uppercase tracking-[0.6px] text-muted">
                  URL secreta del conector (guárdala en Claude)
                </Text>
                <Text selectable className="text-[12px] text-foreground">
                  {mcpUrl}
                </Text>
                <PillButton
                  label="Copiar URL MCP"
                  icon="copy"
                  size="sm"
                  onPress={async () => {
                    await Clipboard.setStringAsync(mcpUrl);
                    void hapticSuccess();
                    toast.show({ label: "URL del conector MCP copiada.", variant: "success" });
                  }}
                />
              </View>
            ) : null}
            <View className="flex-row flex-wrap gap-2">
              <PillButton
                label={mcpStatus ? "Generar nueva llave" : "Activar conector MCP"}
                icon="key"
                size="sm"
                isLoading={busy}
                disabled={!live}
                onPress={async () => {
                  setBusy(true);
                  try {
                    const url = await issuePortalMcpKey(portal.id);
                    setMcpUrl(url);
                    setMcpStatus({ created_at: new Date().toISOString() });
                    void hapticSuccess();
                    toast.show({ label: "Llave MCP generada.", variant: "success" });
                  } catch (e) {
                    toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                  } finally {
                    setBusy(false);
                  }
                }}
              />
              {mcpStatus ? (
                <PillButton
                  label="Revocar"
                  icon="xmark"
                  size="sm"
                  variant="danger-soft"
                  disabled={busy || !live}
                  onPress={() =>
                    confirmAction({
                      title: "¿Desconectar Claude MCP?",
                      message: "La URL anterior dejará de funcionar de inmediato.",
                      confirmLabel: "Revocar",
                      onConfirm: async () => {
                        setBusy(true);
                        try {
                          await revokePortalMcpKey(portal.id);
                          setMcpStatus(null);
                          setMcpUrl(null);
                          toast.show({ label: "Conector MCP revocado.", variant: "default" });
                        } catch (e) {
                          toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                        } finally {
                          setBusy(false);
                        }
                      },
                    })
                  }
                />
              ) : null}
            </View>
          </FormCard>

          <FormCard title="QR directo de este portal" icon="globe">
            <View className="items-center gap-3 py-1">
              <NativeQr value={portalUrl} size={184} />
              <Text className="text-center text-[11.5px] text-muted">{portalUrl}</Text>
              <View className="flex-row flex-wrap justify-center gap-2">
                <PillButton
                  label="Copiar enlace"
                  icon="copy"
                  size="sm"
                  variant="secondary"
                  onPress={async () => {
                    await Clipboard.setStringAsync(portalUrl);
                    toast.show({ label: "Enlace del portal copiado.", variant: "success" });
                  }}
                />
                <PillButton
                  label="Compartir"
                  icon="arrow-shape-turn-up-right"
                  size="sm"
                  onPress={() => void Share.share({ message: `Portal de ${portal.name}: ${portalUrl}` })}
                />
              </View>
            </View>
          </FormCard>
        </>
      )}
    </Hoja>
  );
}

// ── Hoja de Nuevo Portal ──

function NewPortalHoja({
  data,
  live,
  onClose,
  onReload,
}: {
  data: NgData;
  live: boolean;
  onClose: () => void;
  onReload: () => Promise<void>;
}): JSX.Element {
  const { refresh: refreshPortal } = usePortal();
  const { toast } = useToast();

  const [crmId, setCrmId] = useState("");
  const [name, setName] = useState("");
  const [industry, setIndustry] = useState("");
  const [accentHex, setAccentHex] = useState<string>(PORTAL_COLORS[0]);
  const [preset, setPreset] = useState<"base" | "colabora" | "ver" | "todo">("base");
  const [welcome, setWelcome] = useState("");
  const [inviteOn, setInviteOn] = useState(true);
  const [email, setEmail] = useState("");
  const [person, setPerson] = useState("");
  const [busy, setBusy] = useState(false);
  const [creds, setCreds] = useState<{ email: string; password: string; name?: string; portalName: string } | null>(null);

  async function handleCreate(): Promise<void> {
    if (!name.trim()) {
      toast.show({ label: "Ponle nombre al portal.", variant: "warning" });
      return;
    }
    if (!live) {
      toast.show({ label: "Conecta con tu cuenta del estudio para crear portales.", variant: "default" });
      return;
    }
    setBusy(true);
    try {
      const presetObj = ADMIN_PRESETS.find((p) => p.id === preset) || ADMIN_PRESETS[1];
      const created = await createAdminPortal({
        name: name.trim(),
        industry: industry.trim(),
        accent: accentHex,
        welcome:
          welcome.trim() ||
          `Hola, ${name.trim()}: aquí verás cada avance de tu proyecto y lo que necesites de nosotros.`,
        crm_customer_id: crmId || null,
        perms: presetObj.build(),
      });
      let password: string | null = null;
      const cleanEmail = email.trim().toLowerCase();
      if (inviteOn && /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(cleanEmail)) {
        try {
          const inv = await invitePortalMember({
            client_id: created.id,
            email: cleanEmail,
            name: person.trim(),
            role: "owner",
          });
          password = inv.password;
        } catch (err) {
          toast.show({
            label: `Portal creado, pero falló la invitación: ${err instanceof Error ? err.message : "error"}`,
            variant: "warning",
          });
        }
      }
      await onReload();
      void refreshPortal().catch(() => {});
      void hapticSuccess();
      if (password && cleanEmail) {
        setCreds({ email: cleanEmail, password, name: person.trim(), portalName: created.name });
      } else {
        toast.show({ label: `Portal «${created.name}» creado.`, variant: "success" });
        onClose();
      }
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo crear el portal.", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={onClose}
      eyebrow="Portales"
      title={creds ? "Portal listo" : "Nuevo portal"}
      footer={
        creds ? (
          <PillButton label="Listo" icon="check" size="sm" onPress={onClose} />
        ) : (
          <View className="w-full flex-row justify-end gap-2">
            <PillButton label="Cancelar" size="sm" variant="ghost" disabled={busy} onPress={onClose} />
            <PillButton label="Crear portal" icon="plus" size="sm" isLoading={busy} onPress={() => void handleCreate()} />
          </View>
        )
      }
    >
      {creds ? (
        <CredentialsBox
          email={creds.email}
          password={creds.password}
          name={creds.name}
          portalName={creds.portalName}
        />
      ) : (
        <>
          <FormCard title="Datos del portal" icon="globe">
            {data.customers.length ? (
              <DropdownSelect
                label="Cliente en Negocio (opcional)"
                placeholder="Sin vincular"
                allowEmpty
                emptyLabel="Sin vincular"
                options={data.customers.map((c) => ({
                  id: c.id,
                  label: c.company || c.name,
                  description: c.company ? c.name : c.email,
                }))}
                value={crmId}
                onChange={(cid) => {
                  setCrmId(cid);
                  const c = data.customers.find((x) => x.id === cid);
                  if (c) {
                    if (!name.trim()) setName(c.company || c.name);
                    if (!email.trim() && c.email) setEmail(c.email);
                    if (!person.trim() && c.name) setPerson(c.name);
                  }
                }}
              />
            ) : null}
            <FieldBox
              label="Nombre del portal"
              required
              value={name}
              onChangeText={setName}
              placeholder="Ej. Café del Sur"
              maxLength={120}
            />
            <FieldBox
              label="Sector (opcional)"
              value={industry}
              onChangeText={setIndustry}
              placeholder="Restaurante, tienda, salud…"
              maxLength={80}
            />
            <View className="gap-1.5">
              <Text className="text-[12px] font-semibold text-muted">Color de marca</Text>
              <View className="flex-row flex-wrap gap-2">
                {PORTAL_COLORS.map((hex) => {
                  const on = accentHex.toLowerCase() === hex.toLowerCase();
                  return (
                    <ScalePressable
                      key={hex}
                      onPress={() => setAccentHex(hex)}
                      scaleTo={0.9}
                      style={{
                        backgroundColor: hex,
                        borderWidth: on ? 3 : 0,
                        borderColor: "#ffffff",
                      }}
                      className="h-8 w-8 items-center justify-center rounded-full"
                    >
                      {on ? <PortalIcon name="check" size={13} color="#ffffff" /> : null}
                    </ScalePressable>
                  );
                })}
              </View>
            </View>
            <ChipGroup
              label="Permisos iniciales"
              options={ADMIN_PRESETS.map((p) => ({ id: p.id, label: p.label }))}
              value={preset}
              onChange={(v) => setPreset(v as typeof preset)}
            />
            <FieldBox
              label="Bienvenida (opcional)"
              value={welcome}
              onChangeText={setWelcome}
              multiline
              maxLength={500}
            />
          </FormCard>

          <FormCard title="Primer acceso (dueño)" icon="key">
            <SwitchRow
              label="Invitar cliente al crear"
              description="Genera contraseña temporal lista para compartir."
              value={inviteOn}
              onChange={setInviteOn}
            />
            {inviteOn ? (
              <>
                <FieldBox
                  label="Correo"
                  value={email}
                  onChangeText={setEmail}
                  placeholder="cliente@empresa.com"
                  keyboardType="email-address"
                  autoCapitalize="none"
                />
                <FieldBox
                  label="Nombre del contacto"
                  value={person}
                  onChangeText={setPerson}
                  placeholder="Nombre y apellido"
                />
              </>
            ) : null}
          </FormCard>
        </>
      )}
    </Hoja>
  );
}

// ── Hoja de Administración de Usuario / Cuenta ──

function UserAdminHoja({
  user,
  clients,
  memberships,
  selfId,
  live,
  onClose,
  onReload,
}: {
  user: AdminAuthUser;
  clients: PortalClient[];
  memberships: PortalMember[];
  selfId: string | null;
  live: boolean;
  onClose: () => void;
  onReload: () => Promise<void>;
}): JSX.Element {
  const { toast } = useToast();
  const [busy, setBusy] = useState(false);
  const [addPortalId, setAddPortalId] = useState("");
  const [addRole, setAddRole] = useState<"owner" | "member" | "viewer">("member");
  const [newPass, setNewPass] = useState<string | null>(null);

  const isSelf = selfId === user.id;
  const memberPortalIds = new Set(memberships.map((m) => m.client_id));
  const availablePortals = clients.filter((c) => !c.archived && !memberPortalIds.has(c.id));

  return (
    <Hoja
      open
      onClose={onClose}
      eyebrow={user.studio ? "Cuenta del estudio" : "Cuenta de cliente"}
      title={user.name || user.email}
      subtitle={user.email}
    >
      {newPass ? (
        <CredentialsBox
          email={user.email}
          password={newPass}
          name={user.name}
          onDismiss={() => setNewPass(null)}
        />
      ) : null}

      <FormCard title={`Portales asignados (${memberships.length})`} icon="globe">
        {memberships.length === 0 ? (
          <Text className="text-[12.5px] text-muted">
            {user.studio ? "Las cuentas del estudio pueden entrar a todos los portales." : "Sin portales asignados todavía."}
          </Text>
        ) : (
          memberships.map((m) => {
            const p = clients.find((c) => c.id === m.client_id);
            const roleLabel = PORTAL_ROLES.find((r) => r.id === m.role)?.label || "Equipo";
            return (
              <View key={m.client_id} className="flex-row items-center justify-between gap-2">
                <View className="min-w-0 flex-1">
                  <Text className="text-[13.5px] font-semibold text-foreground" numberOfLines={1}>
                    {p?.name || "Portal"}
                  </Text>
                  <Text className="text-[11.5px] text-muted">{roleLabel}</Text>
                </View>
                {live && m.client_id ? (
                  <PillButton
                    label="Quitar"
                    size="sm"
                    variant="ghost"
                    disabled={busy}
                    onPress={async () => {
                      setBusy(true);
                      try {
                        await removePortalMember(m.client_id!, user.id);
                        await onReload();
                        toast.show({ label: "Quitado del portal.", variant: "default" });
                      } catch (e) {
                        toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                      } finally {
                        setBusy(false);
                      }
                    }}
                  />
                ) : null}
              </View>
            );
          })
        )}

        {live && availablePortals.length > 0 ? (
          <View className="gap-2 pt-2">
            <DropdownSelect
              label="Añadir a otro portal"
              placeholder="Elegir portal…"
              options={availablePortals.map((c) => ({ id: c.id, label: c.name }))}
              value={addPortalId}
              onChange={setAddPortalId}
            />
            <ChipGroup
              options={PORTAL_ROLES.map((r) => ({ id: r.id, label: r.label }))}
              value={addRole}
              onChange={(v) => setAddRole(v as "owner" | "member" | "viewer")}
            />
            <PillButton
              label="Dar acceso"
              icon="plus"
              size="sm"
              disabled={!addPortalId}
              isLoading={busy}
              onPress={async () => {
                if (!addPortalId) return;
                setBusy(true);
                try {
                  await invitePortalMember({
                    client_id: addPortalId,
                    email: user.email,
                    name: user.name || "",
                    role: addRole,
                  });
                  setAddPortalId("");
                  await onReload();
                  toast.show({ label: "Acceso añadido.", variant: "success" });
                } catch (e) {
                  toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                } finally {
                  setBusy(false);
                }
              }}
            />
          </View>
        ) : null}
      </FormCard>

      <FormCard title="Seguridad y accesos" icon="key">
        <View className="flex-row flex-wrap gap-2">
          <PillButton
            label="Nueva contraseña"
            icon="key"
            size="sm"
            variant="secondary"
            disabled={!live || busy}
            onPress={async () => {
              setBusy(true);
              try {
                const pass = await resetAdminUserPassword(user.id);
                setNewPass(pass);
                void hapticSuccess();
              } catch (e) {
                toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
              } finally {
                setBusy(false);
              }
            }}
          />
          <PillButton
            label="Copiar enlace mágico"
            icon="link"
            size="sm"
            variant="secondary"
            disabled={!live || busy}
            onPress={async () => {
              try {
                const link = await generatePortalMagicLink(user.email);
                await Clipboard.setStringAsync(link);
                toast.show({ label: "Enlace mágico (1 h) copiado.", variant: "success" });
              } catch (e) {
                toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
              }
            }}
          />
        </View>
        {!isSelf && live ? (
          <SwitchRow
            label="Acceso de Estudio (admin)"
            description="Puede ver y administrar todos los portales."
            value={user.studio}
            onChange={async (next) => {
              setBusy(true);
              try {
                await setAdminUserStudio(user.id, next);
                await onReload();
                toast.show({
                  label: next ? "Promovido a administrador del estudio." : "Permiso de estudio retirado.",
                  variant: "success",
                });
              } catch (e) {
                toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
              } finally {
                setBusy(false);
              }
            }}
          />
        ) : null}
        {!isSelf && live ? (
          <PillButton
            label="Eliminar cuenta"
            icon="trash-bin"
            size="sm"
            variant="danger-soft"
            disabled={busy}
            onPress={() =>
              confirmAction({
                title: `¿Eliminar a ${user.email}?`,
                message: "Pierde el acceso a todos los portales. No se puede deshacer.",
                confirmLabel: "Eliminar",
                onConfirm: async () => {
                  setBusy(true);
                  try {
                    await deleteAdminUser(user.id);
                    await onReload();
                    toast.show({ label: "Cuenta eliminada.", variant: "default" });
                    onClose();
                  } catch (e) {
                    toast.show({ label: e instanceof Error ? e.message : "Error", variant: "danger" });
                  } finally {
                    setBusy(false);
                  }
                },
              })
            }
          />
        ) : null}
      </FormCard>
    </Hoja>
  );
}

// ── Hoja de Nueva Cuenta ──

function NewUserHoja({
  clients,
  live,
  onClose,
  onReload,
}: {
  clients: PortalClient[];
  live: boolean;
  onClose: () => void;
  onReload: () => Promise<void>;
}): JSX.Element {
  const { toast } = useToast();
  const active = clients.filter((c) => !c.archived);
  const [kind, setKind] = useState<"client" | "studio">("client");
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [portalId, setPortalId] = useState(active[0]?.id || "");
  const [role, setRole] = useState<"owner" | "member" | "viewer">("owner");
  const [busy, setBusy] = useState(false);
  const [creds, setCreds] = useState<{ email: string; password: string; name?: string } | null>(null);

  async function handleCreate(): Promise<void> {
    const clean = email.trim().toLowerCase();
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(clean)) {
      toast.show({ label: "Escribe un correo válido.", variant: "warning" });
      return;
    }
    if (!live) {
      toast.show({ label: "Crear cuentas requiere sesión en vivo.", variant: "default" });
      return;
    }
    setBusy(true);
    try {
      const res = await createAdminUser({
        email: clean,
        name: name.trim(),
        studio: kind === "studio",
        portals: kind === "client" && portalId ? [{ client_id: portalId, role }] : [],
      });
      await onReload();
      void hapticSuccess();
      if (res.password) {
        setCreds({ email: clean, password: res.password, name: name.trim() });
      } else {
        toast.show({ label: `${clean} ya existía: acceso actualizado.`, variant: "success" });
        onClose();
      }
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo crear la cuenta.", variant: "danger" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <Hoja
      open
      onClose={onClose}
      eyebrow="Accesos"
      title={creds ? "Cuenta creada" : "Nueva cuenta"}
      footer={
        creds ? (
          <PillButton label="Listo" icon="check" size="sm" onPress={onClose} />
        ) : (
          <View className="w-full flex-row justify-end gap-2">
            <PillButton label="Cancelar" size="sm" variant="ghost" disabled={busy} onPress={onClose} />
            <PillButton label="Crear cuenta" icon="plus" size="sm" isLoading={busy} onPress={() => void handleCreate()} />
          </View>
        )
      }
    >
      {creds ? (
        <CredentialsBox email={creds.email} password={creds.password} name={creds.name} />
      ) : (
        <FormCard title="Datos de la cuenta" icon="person">
          <Segment
            items={[
              { id: "client", label: "Cliente" },
              { id: "studio", label: "Estudio (admin)" },
            ]}
            value={kind}
            onChange={(v) => setKind(v as "client" | "studio")}
          />
          <FieldBox label="Nombre" value={name} onChangeText={setName} placeholder="Nombre y apellido" />
          <FieldBox
            label="Correo"
            required
            value={email}
            onChangeText={setEmail}
            placeholder="correo@empresa.com"
            keyboardType="email-address"
            autoCapitalize="none"
          />
          {kind === "client" && active.length > 0 ? (
            <>
              <DropdownSelect
                label="Portal"
                options={active.map((c) => ({ id: c.id, label: c.name }))}
                value={portalId}
                onChange={setPortalId}
              />
              <ChipGroup
                label="Rol"
                options={PORTAL_ROLES.map((r) => ({ id: r.id, label: r.label }))}
                value={role}
                onChange={(v) => setRole(v as "owner" | "member" | "viewer")}
              />
            </>
          ) : null}
        </FormCard>
      )}
    </Hoja>
  );
}

// ── Sección principal de Negocio › Portales ──

export function PortalesSection({ data }: { data: NgData }): JSX.Element {
  const { mode, studio, userId, portals: localPortals } = usePortal();
  const { toast } = useToast();
  const muted = useThemeColor("muted");
  const accent = useThemeColor("accent");
  const live = mode === "live" && studio;

  const [subTab, setSubTab] = useState<"portales" | "accesos" | "qr">("portales");
  const [snap, setSnap] = useState<AdminSnapshot | null>(null);
  const [loading, setLoading] = useState(live);
  const [err, setErr] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [showArchived, setShowArchived] = useState(false);
  const [userFilter, setUserFilter] = useState<"all" | "client" | "studio">("all");

  // Hojas (una sola a la vez, cero modales anidados)
  const [activePortalId, setActivePortalId] = useState<string | null>(null);
  const [newPortalOpen, setNewPortalOpen] = useState(false);
  const [activeUserId, setActiveUserId] = useState<string | null>(null);
  const [newUserOpen, setNewUserOpen] = useState(false);

  const load = useCallback(async () => {
    if (!live) return;
    setLoading(true);
    setErr(null);
    try {
      const next = await fetchAdminSnapshot();
      setSnap(next);
    } catch (e) {
      setErr(e instanceof Error ? e.message : "No se pudieron cargar los portales.");
    } finally {
      setLoading(false);
    }
  }, [live]);

  useEffect(() => {
    if (!live) return;
    let alive = true;
    void fetchAdminSnapshot()
      .then((next) => {
        if (alive) {
          setSnap(next);
          setErr(null);
        }
      })
      .catch((e) => {
        if (alive) {
          setErr(e instanceof Error ? e.message : "No se pudieron cargar los portales.");
        }
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [live]);

  const effectiveSnap: AdminSnapshot = useMemo(() => {
    if (live && snap) return snap;
    return {
      clients: localPortals.map((e) => e.client),
      members: localPortals.map((e) => ({ ...e.member, client_id: e.client.id })),
      users: [],
    };
  }, [live, snap, localPortals]);

  const activeClients = effectiveSnap.clients.filter((c) => !c.archived);
  const archivedClients = effectiveSnap.clients.filter((c) => c.archived);
  const q = fold(query.trim());

  const shownClients = useMemo(
    () =>
      effectiveSnap.clients.filter((c) => {
        if (!showArchived && c.archived) return false;
        if (!q) return true;
        return fold(`${c.name} ${c.industry || ""}`).includes(q);
      }),
    [effectiveSnap.clients, showArchived, q],
  );

  const shownUsers = useMemo(
    () =>
      effectiveSnap.users.filter((u) => {
        if (userFilter === "studio" && !u.studio) return false;
        if (userFilter === "client" && u.studio) return false;
        if (!q) return true;
        return fold(`${u.name || ""} ${u.email}`).includes(q);
      }),
    [effectiveSnap.users, userFilter, q],
  );

  const activePortal = activePortalId
    ? effectiveSnap.clients.find((c) => c.id === activePortalId) || null
    : null;
  const activeUser = activeUserId
    ? effectiveSnap.users.find((u) => u.id === activeUserId) || null
    : null;

  return (
    <View className="gap-4">
      <KpiGrid
        items={[
          { label: "Portales activos", value: String(activeClients.length), tone: "accent" },
          {
            label: "Cuentas",
            value: String(live ? effectiveSnap.users.length : effectiveSnap.members.length),
            tone: "success",
          },
          { label: "Archivados", value: String(archivedClients.length) },
        ]}
      />

      <Segment
        items={[
          { id: "portales", label: `Portales (${activeClients.length})` },
          { id: "accesos", label: `Accesos (${effectiveSnap.users.length})` },
          { id: "qr", label: "QR" },
        ]}
        value={subTab}
        onChange={(v) => setSubTab(v as typeof subTab)}
      />

      {err ? (
        <Widget>
          <EmptyCard
            icon="triangle-exclamation"
            title="No se pudo cargar"
            description={err}
            action={<PillButton label="Reintentar" icon="arrows-rotate-right" size="sm" onPress={() => void load()} />}
          />
        </Widget>
      ) : loading && !snap ? (
        <View className="items-center justify-center py-10">
          <Spinner size="md" color={accent} />
        </View>
      ) : subTab === "portales" ? (
        <>
          <View className="flex-row items-center gap-2">
            <View className="flex-1">
              <SearchBar value={query} onChangeText={setQuery} placeholder="Buscar portal…" />
            </View>
            <PillButton label="Nuevo" icon="plus" size="sm" onPress={() => setNewPortalOpen(true)} />
          </View>

          {archivedClients.length > 0 ? (
            <SwitchRow
              label={`Mostrar archivados (${archivedClients.length})`}
              value={showArchived}
              onChange={setShowArchived}
            />
          ) : null}

          {shownClients.length === 0 ? (
            <Widget>
              <EmptyCard
                icon="globe"
                title={q ? "Sin coincidencias" : "Todavía no hay portales"}
                description="Crea un portal para cada cliente o actívalo en 1 clic al ganar un lead."
                action={<PillButton label="Nuevo portal" icon="plus" size="sm" onPress={() => setNewPortalOpen(true)} />}
              />
            </Widget>
          ) : (
            <NgList>
              {shownClients.map((p) => {
                const pMembers = effectiveSnap.members.filter((m) => m.client_id === p.id);
                const customer = p.crm_customer_id
                  ? data.customers.find((c) => c.id === p.crm_customer_id)
                  : null;
                const changed = changedPermsCount(p);
                const color = p.accent || accent;
                return (
                  <NgRow
                    key={p.id}
                    prefix={
                      <View
                        style={{ backgroundColor: hexWithAlpha(color, 0.18) }}
                        className="h-9 w-9 items-center justify-center rounded-xl"
                      >
                        <Text style={{ color }} className="text-[12px] font-bold">
                          {initials(p.name)}
                        </Text>
                      </View>
                    }
                    title={p.name}
                    description={[
                      p.archived ? "Archivado" : "",
                      customer ? `Cliente: ${customer.company || customer.name}` : p.industry || "Sin ficha en Negocio",
                      `${pMembers.length} ${pMembers.length === 1 ? "persona" : "personas"}`,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                    right={
                      <View className="flex-row items-center gap-1.5">
                        {changed > 0 ? <Tone label={`${changed} perm.`} tone="accent" /> : null}
                        <PortalIcon name="chevron-right" size={14} color={muted} />
                      </View>
                    }
                    onPress={() => setActivePortalId(p.id)}
                  />
                );
              })}
            </NgList>
          )}
        </>
      ) : subTab === "accesos" ? (
        !live ? (
          <Widget>
            <EmptyCard
              icon="key"
              title="Accesos en modo en vivo"
              description="Inicia sesión con tu cuenta del estudio para listar, crear y administrar usuarios reales."
            />
          </Widget>
        ) : (
          <>
            <View className="flex-row items-center gap-2">
              <View className="flex-1">
                <SearchBar value={query} onChangeText={setQuery} placeholder="Buscar correo o nombre…" />
              </View>
              <PillButton label="Nueva" icon="plus" size="sm" onPress={() => setNewUserOpen(true)} />
            </View>
            <ChipGroup
              options={[
                { id: "all", label: `Todos (${effectiveSnap.users.length})` },
                { id: "client", label: `Clientes (${effectiveSnap.users.filter((u) => !u.studio).length})` },
                { id: "studio", label: `Estudio (${effectiveSnap.users.filter((u) => u.studio).length})` },
              ]}
              value={userFilter}
              onChange={(v) => setUserFilter(v as typeof userFilter)}
            />
            {shownUsers.length === 0 ? (
              <Widget>
                <EmptyCard icon="persons" title="Ninguna cuenta coincide" description="Prueba con otro filtro." />
              </Widget>
            ) : (
              <NgList>
                {shownUsers.map((u) => {
                  const mCount = effectiveSnap.members.filter((m) => m.user_id === u.id).length;
                  return (
                    <NgRow
                      key={u.id}
                      icon={u.studio ? "sparkles" : "person"}
                      color={u.studio ? accent : undefined}
                      title={u.name || u.email}
                      description={[
                        u.name ? u.email : "",
                        u.studio ? "Estudio (admin)" : `${mCount} ${mCount === 1 ? "portal" : "portales"}`,
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                      onPress={() => setActiveUserId(u.id)}
                      right={<PortalIcon name="chevron-right" size={14} color={muted} />}
                    />
                  );
                })}
              </NgList>
            )}
          </>
        )
      ) : (
        <FormCard title="Compartir el portal en persona" icon="globe">
          <View className="items-center gap-3 py-2">
            <NativeQr value={PORTAL_APP_ORIGIN_URL} size={212} />
            <Text className="text-center text-[13px] font-semibold text-foreground">
              Escanea para abrir e instalar el portal
            </Text>
            <Text className="text-center text-[12px] text-muted">{PORTAL_APP_ORIGIN_URL}</Text>
            <View className="flex-row flex-wrap justify-center gap-2 pt-1">
              <PillButton
                label="Copiar enlace"
                icon="copy"
                size="sm"
                variant="secondary"
                onPress={async () => {
                  await Clipboard.setStringAsync(PORTAL_APP_ORIGIN_URL);
                  void hapticSuccess();
                  toast.show({ label: "Enlace del portal copiado.", variant: "success" });
                }}
              />
              <PillButton
                label="Compartir"
                icon="arrow-shape-turn-up-right"
                size="sm"
                onPress={() =>
                  void Share.share({
                    message: `Accede a tu portal de Schwarck: ${PORTAL_APP_ORIGIN_URL}`,
                  })
                }
              />
            </View>
          </View>
        </FormCard>
      )}

      {/* Hojas secundarias (solo una montada a la vez) */}
      <HojaPresence
        presenceKey={
          activePortal
            ? `pa-${activePortal.id}`
            : newPortalOpen
              ? "pa-new"
              : activeUser
                ? `pu-${activeUser.id}`
                : newUserOpen
                  ? "pu-new"
                  : null
        }
      >
        {activePortal ? (
          <PortalAdminHoja
            portal={activePortal}
            members={effectiveSnap.members.filter((m) => m.client_id === activePortal.id)}
            data={data}
            live={live}
            onClose={() => setActivePortalId(null)}
            onReload={load}
          />
        ) : newPortalOpen ? (
          <NewPortalHoja
            data={data}
            live={live}
            onClose={() => setNewPortalOpen(false)}
            onReload={load}
          />
        ) : activeUser ? (
          <UserAdminHoja
            user={activeUser}
            clients={effectiveSnap.clients}
            memberships={effectiveSnap.members.filter((m) => m.user_id === activeUser.id)}
            selfId={userId}
            live={live}
            onClose={() => setActiveUserId(null)}
            onReload={load}
          />
        ) : newUserOpen ? (
          <NewUserHoja
            clients={effectiveSnap.clients}
            live={live}
            onClose={() => setNewUserOpen(false)}
            onReload={load}
          />
        ) : null}
      </HojaPresence>
    </View>
  );
}
