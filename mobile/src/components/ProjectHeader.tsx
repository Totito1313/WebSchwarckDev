import type { JSX, ReactNode } from "react";
import { Text, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { PillButton, PortalLogo } from "@/components/PortalUI";
import { useNegocio } from "@/lib/negocio-store";
import { groupOf, groupPortals } from "@/lib/portal-groups";
import { usePortal } from "@/lib/portal-store";

/** La clave del proyecto al estilo Linear: CAF, LGY, PFH… */
export function projectKey(name?: string | null): string {
  const words = String(name || "")
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^A-Za-z0-9 ]/g, " ")
    .split(/\s+/)
    .filter((w) => w && !/^(de|del|la|las|el|los|y|for|the|of|and)$/i.test(w));
  if (!words.length) return "PRJ";
  if (words.length === 1) return words[0].slice(0, 3).toUpperCase();
  return words
    .slice(0, 3)
    .map((w) => w[0])
    .join("")
    .toUpperCase();
}

/** El nombre del cliente de Negocio que agrupa portales (para los anidados). */
export function useCustomerName(): (crmId: string) => string | null {
  const ng = useNegocio();
  return (crmId) => {
    const c = ng.data?.customers.find((x) => x.id === crmId);
    return c ? String(c.company || c.name || "") || null : null;
  };
}

/**
 * Cabecera de cada proyecto (como la de un proyecto en Linear): su logo, su
 * clave, a qué cliente pertenece si va anidado, el título de la sección y una
 * acción a la derecha (el chat, por defecto).
 */
export function ProjectHeader({
  title,
  action,
}: {
  title: string;
  action?: ReactNode;
}): JSX.Element {
  const insets = useSafeAreaInsets();
  const { activeEntry, portals, studio, openOverlay } = usePortal();
  const customerName = useCustomerName();
  const client = activeEntry?.client;
  const group = groupOf(groupPortals(portals, customerName), client?.id);
  const parent = group?.title && group.title !== client?.name ? group.title : null;

  return (
    <View
      style={{ paddingTop: insets.top + 10 }}
      className="flex-row items-center gap-3 px-4 pb-2.5"
    >
      <PortalLogo client={client} size={42} />
      <View className="min-w-0 flex-1">
        <View className="flex-row items-center gap-1.5">
          <View className="rounded-md bg-surface-secondary px-1.5 py-[1px]">
            <Text className="text-[10.5px] font-bold tracking-[0.6px] text-muted">
              {projectKey(client?.name)}
            </Text>
          </View>
          <Text numberOfLines={1} className="min-w-0 shrink text-[12px] font-medium text-muted">
            {parent ? `${parent} · ` : ""}
            {client?.name || "Proyecto"}
          </Text>
        </View>
        <Text
          numberOfLines={1}
          className="text-[25px] font-bold leading-[30px] tracking-tight text-foreground"
        >
          {title}
        </Text>
      </View>
      {action !== undefined ? (
        action
      ) : (
        <PillButton
          label={studio ? "Chat" : "Enviar"}
          icon={studio ? "comments" : "paper-plane"}
          size="sm"
          variant="secondary"
          onPress={() => openOverlay(studio ? { type: "chat" } : { type: "enviar", taskId: null })}
        />
      )}
    </View>
  );
}
