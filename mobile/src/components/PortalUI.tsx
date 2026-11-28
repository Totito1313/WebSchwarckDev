import { Ionicons } from "@expo/vector-icons";
import { useRouter } from "expo-router";
import {
  BottomSheet,
  Button,
  Chip,
  ListGroup,
  Separator,
  Surface,
  useThemeColor,
} from "heroui-native";
import type { BottomSheetRef, ChipColor } from "heroui-native";
import type { ComponentProps, JSX, ReactNode } from "react";
import { useRef } from "react";
import { Pressable, Text, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { contrastText } from "@/lib/format";
import { usePortal } from "@/lib/portal-store";
import type { PortalClient } from "@/lib/types";

type IoniconName = ComponentProps<typeof Ionicons>["name"];

/** Tarjeta enmarcada estilo HeroUI Pro / Schwarck Negocio:
 *  bandeja exterior (`surface-secondary`) + lienzo interior (`surface`). */
export function Widget({
  title,
  subtitle,
  action,
  children,
  className = "",
  bodyClassName = "",
}: {
  title?: string;
  subtitle?: string;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
  bodyClassName?: string;
}): JSX.Element {
  return (
    <Surface
      variant="secondary"
      className={`rounded-[26px] border border-border p-1.5 ${className}`}
    >
      {title || action ? (
        <View className="flex-row items-center justify-between gap-2 px-3 pb-2 pt-2">
          <View className="min-w-0 flex-1">
            {title ? (
              <Text className="text-[13px] font-semibold tracking-tight text-foreground">
                {title}
              </Text>
            ) : null}
            {subtitle ? <Text className="text-[11px] text-muted">{subtitle}</Text> : null}
          </View>
          {action}
        </View>
      ) : null}
      <Surface
        variant="default"
        className={`rounded-[20px] border border-border p-3.5 ${bodyClassName}`}
      >
        {children}
      </Surface>
    </Surface>
  );
}

export interface KpiItem {
  label: string;
  value: string | number;
  detail?: string;
  tone?: "default" | "accent" | "success" | "warning" | "danger";
}

export function KpiGrid({ items }: { items: KpiItem[] }): JSX.Element {
  return (
    <View className="flex-row flex-wrap gap-2.5">
      {items.map((item) => {
        const valueColor =
          item.tone === "accent"
            ? "text-accent"
            : item.tone === "success"
              ? "text-success"
              : item.tone === "warning"
                ? "text-warning"
                : item.tone === "danger"
                  ? "text-danger"
                  : "text-foreground";
        return (
          <View
            key={item.label}
            className="min-w-[46%] flex-1 rounded-2xl bg-surface-secondary p-3"
          >
            <Text className="text-[11px] font-medium text-muted" numberOfLines={1}>
              {item.label}
            </Text>
            <Text className={`mt-1 text-2xl font-bold tracking-tight ${valueColor}`}>
              {item.value}
            </Text>
            {item.detail ? (
              <Text className="mt-0.5 text-[11px] text-muted" numberOfLines={1}>
                {item.detail}
              </Text>
            ) : null}
          </View>
        );
      })}
    </View>
  );
}

export function PortalAvatar({
  client,
  size = 36,
}: {
  client?: PortalClient | null;
  size?: number;
}): JSX.Element {
  const bg = client?.accent || "#00b8d4";
  const fg = contrastText(bg);
  const initials = (client?.name || "SC")
    .split(/\s+/)
    .slice(0, 2)
    .map((w) => w[0]?.toUpperCase() || "")
    .join("");

  return (
    <View
      style={{
        width: size,
        height: size,
        borderRadius: Math.round(size * 0.34),
        backgroundColor: bg,
      }}
      className="items-center justify-center"
    >
      <Text
        style={{ color: fg, fontSize: Math.round(size * 0.38) }}
        className="font-bold tracking-tight"
      >
        {initials || "S"}
      </Text>
    </View>
  );
}

export function StatusChip({
  label,
  color = "default",
}: {
  label: string;
  color?: ChipColor;
}): JSX.Element {
  return (
    <Chip size="sm" variant="soft" color={color}>
      <Chip.Label>{label}</Chip.Label>
    </Chip>
  );
}

export function EmptyCard({
  icon,
  title,
  description,
}: {
  icon: IoniconName;
  title: string;
  description?: string;
}): JSX.Element {
  const muted = useThemeColor("muted");
  return (
    <View className="items-center justify-center gap-2 py-6">
      <View className="h-11 w-11 items-center justify-center rounded-2xl bg-surface-secondary">
        <Ionicons name={icon} size={22} color={muted} />
      </View>
      <Text className="text-center text-sm font-semibold text-foreground">{title}</Text>
      {description ? (
        <Text className="max-w-[260px] text-center text-xs leading-5 text-muted">
          {description}
        </Text>
      ) : null}
    </View>
  );
}

export function PortalHeader({
  title,
  subtitle,
  rightSlot,
}: {
  title: string;
  subtitle?: string;
  rightSlot?: ReactNode;
}): JSX.Element {
  const insets = useSafeAreaInsets();
  const router = useRouter();
  const { activeEntry, portals, studio, mode, offline, selectPortal } = usePortal();
  const muted = useThemeColor("muted");
  const fg = useThemeColor("foreground");
  const switcherRef = useRef<BottomSheetRef>(null);

  const canSwitch = portals.length > 1;

  return (
    <>
      <View
        style={{ paddingTop: insets.top + 8 }}
        className="border-b border-border bg-background px-4 pb-3"
      >
        <View className="flex-row items-center justify-between gap-3">
          <Pressable
            onPress={() => {
              if (canSwitch) switcherRef.current?.present();
            }}
            className="min-w-0 flex-1 flex-row items-center gap-3 active:opacity-80"
          >
            <PortalAvatar client={activeEntry?.client} size={38} />
            <View className="min-w-0 flex-1">
              <View className="flex-row items-center gap-1.5">
                <Text
                  className="text-[16px] font-bold tracking-tight text-foreground"
                  numberOfLines={1}
                >
                  {activeEntry?.client.name || title}
                </Text>
                {canSwitch ? <Ionicons name="chevron-down" size={14} color={muted} /> : null}
              </View>
              <View className="flex-row items-center gap-1.5">
                <Text className="text-[12px] text-muted" numberOfLines={1}>
                  {subtitle || title}
                </Text>
                {mode !== "live" ? (
                  <Chip size="sm" variant="soft" color="accent">
                    <Chip.Label>{studio ? "Demo Estudio" : "Demo"}</Chip.Label>
                  </Chip>
                ) : null}
                {offline ? (
                  <Chip size="sm" variant="soft" color="warning">
                    <Chip.Label>Caché</Chip.Label>
                  </Chip>
                ) : null}
              </View>
            </View>
          </Pressable>

          <View className="flex-row items-center gap-2">
            {rightSlot}
            <Pressable
              onPress={() => router.push("/perfil")}
              accessibilityLabel="Abrir perfil y ajustes"
              className="h-9 w-9 items-center justify-center rounded-full border border-border bg-surface active:opacity-75"
            >
              <Ionicons name="person-outline" size={18} color={fg} />
            </Pressable>
          </View>
        </View>
      </View>

      <BottomSheet ref={switcherRef} detents={["auto"]}>
        <BottomSheet.Content>
          <BottomSheet.Header>
            <BottomSheet.Title>Cambiar portal</BottomSheet.Title>
            <BottomSheet.Description>
              Selecciona el cliente con el que quieres trabajar.
            </BottomSheet.Description>
          </BottomSheet.Header>
          <BottomSheet.Body className="gap-2 pb-4">
            <ListGroup>
              {portals.map((entry, idx) => {
                const isSelected = entry.client.id === activeEntry?.client.id;
                return (
                  <View key={entry.client.id}>
                    {idx > 0 ? <Separator /> : null}
                    <ListGroup.Item
                      onPress={() => {
                        switcherRef.current?.dismiss();
                        void selectPortal(entry.client.id);
                      }}
                    >
                      <ListGroup.ItemPrefix>
                        <PortalAvatar client={entry.client} size={34} />
                      </ListGroup.ItemPrefix>
                      <ListGroup.ItemContent>
                        <ListGroup.ItemTitle>{entry.client.name}</ListGroup.ItemTitle>
                        <ListGroup.ItemDescription>
                          {entry.client.industry || "Portal activo"}
                        </ListGroup.ItemDescription>
                      </ListGroup.ItemContent>
                      <ListGroup.ItemSuffix>
                        {entry.alerts ? (
                          <StatusChip label={`${entry.alerts}`} color="warning" />
                        ) : isSelected ? (
                          <Ionicons name="checkmark-circle" size={20} color="#00b8d4" />
                        ) : null}
                      </ListGroup.ItemSuffix>
                    </ListGroup.Item>
                  </View>
                );
              })}
            </ListGroup>
          </BottomSheet.Body>
        </BottomSheet.Content>
      </BottomSheet>
    </>
  );
}

export function BiometricLockScreen(): JSX.Element {
  const { unlockWithBiometrics, signOut, activeEntry } = usePortal();
  const accent = useThemeColor("accent");

  return (
    <View className="flex-1 items-center justify-center bg-background px-6">
      <Widget className="w-full max-w-[360px]" bodyClassName="items-center gap-5 py-7">
        <View className="h-16 w-16 items-center justify-center rounded-3xl bg-surface-secondary">
          <Ionicons name="finger-print-outline" size={34} color={accent} />
        </View>
        <View className="items-center gap-1">
          <Text className="text-xl font-bold text-foreground">Portal bloqueado</Text>
          <Text className="text-center text-xs leading-5 text-muted">
            Usa tu huella o Face ID para acceder a{" "}
            {activeEntry?.client.name || "tu portal Schwarck"}.
          </Text>
        </View>
        <Button
          variant="primary"
          size="lg"
          className="w-full"
          onPress={() => void unlockWithBiometrics()}
        >
          <Button.Label>Desbloquear ahora</Button.Label>
        </Button>
        <Button variant="ghost" size="sm" onPress={() => void signOut()}>
          <Button.Label>Cambiar cuenta</Button.Label>
        </Button>
      </Widget>
    </View>
  );
}
