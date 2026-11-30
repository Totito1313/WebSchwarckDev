// Negocio del estudio en el teléfono: el mismo panel de schwarckdev.com/admin/negocio
// (facturas, gastos, proyectos, tareas y horas) con ergonomía móvil.

import * as WebBrowser from "expo-web-browser";
import { useLocalSearchParams, useRouter } from "expo-router";
import { Alert as HeroAlert, ScrollShadow, useThemeColor, useToast } from "heroui-native";
import type { ComponentRef, JSX } from "react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { RefreshControl, ScrollView, Text, View } from "react-native";
import Animated, { FadeIn } from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import {
  ActividadSection,
  DocumentosSection,
  GastosSection,
  HorasSection,
  ResumenSection,
  TrabajoSection,
} from "@/components/negocio/NegocioSections";
import { HojaPresence } from "@/components/HojaPresence";
import { ClientesSection } from "@/components/negocio/NegocioClients";
import { PaginasSection } from "@/components/negocio/NegocioPages";
import { NegocioSheetHost } from "@/components/negocio/NegocioSheets";
import {
  NgConnectPanel,
  NgList,
  NgPendingPhotoBanner,
  NgRow,
  NgSyncChip,
  NgUiProvider,
} from "@/components/negocio/NegocioKit";
import type { NgSheet } from "@/components/negocio/NegocioKit";
import {
  EmptyCard,
  Hoja,
  PillButton,
  PortalIcon,
  PortalSkeleton,
  ScalePressable,
  Segment,
  Widget,
  confirmAction,
} from "@/components/PortalUI";
import { findTaskByKey, runningEntry } from "@/lib/negocio-calc";
import { NEGOCIO_ORIGIN, useNegocio } from "@/lib/negocio-store";
import type { NgSection } from "@/lib/negocio-types";
import { hapticTap, usePortal } from "@/lib/portal-store";

const SECTIONS: { id: NgSection; label: string }[] = [
  { id: "resumen", label: "Resumen" },
  { id: "documentos", label: "Documentos" },
  { id: "clientes", label: "Clientes" },
  { id: "gastos", label: "Gastos" },
  { id: "trabajo", label: "Trabajo" },
  { id: "horas", label: "Horas" },
  { id: "paginas", label: "Páginas" },
  { id: "actividad", label: "Actividad" },
];

const isSection = (v?: string): v is NgSection => SECTIONS.some((s) => s.id === v);

export default function NegocioScreen(): JSX.Element {
  const router = useRouter();
  const insets = useSafeAreaInsets();
  const params = useLocalSearchParams<{ s?: string; nuevo?: string; id?: string; clave?: string }>();
  const { toast } = useToast();
  const fg = useThemeColor("foreground");
  const background = useThemeColor("background");
  const accent = useThemeColor("accent");

  const { mode } = usePortal();
  const {
    available,
    source,
    data,
    loading,
    needsLogin,
    error,
    notice,
    clearNotice,
    refresh,
    disconnect,
    previewDemo,
    pending,
  } = useNegocio();

  const [section, setSection] = useState<NgSection>(isSection(params.s) ? params.s : "resumen");
  const [sheet, setSheet] = useState<NgSheet | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const scrollRef = useRef<ComponentRef<typeof ScrollView> | null>(null);
  const [handledParams, setHandledParams] = useState(false);

  const ui = useMemo(
    () => ({
      open: (next: NgSheet) => setSheet(next),
      close: () => setSheet(null),
      goSection: (next: NgSection) => {
        void hapticTap();
        setSection(next);
        scrollRef.current?.scrollTo({ y: 0, animated: true });
      },
    }),
    [],
  );

  // Atajos que llegan desde la paleta de comandos o el Inicio (/negocio?nuevo=gasto):
  // se resuelven una sola vez, en cuanto hay datos.
  if (data && !handledParams) {
    setHandledParams(true);
    const nuevo = params.nuevo;
    let first: NgSheet | null = null;
    if (nuevo === "gasto") first = { kind: "expense" };
    else if (nuevo === "gasto-foto") first = { kind: "expense", pending: true };
    else if (nuevo === "tarea") first = { kind: "task" };
    else if (nuevo === "horas") first = { kind: "time" };
    else if (nuevo === "proyecto") first = { kind: "project" };
    else if (nuevo === "factura") first = { kind: "newdoc", type: "invoice" };
    else if (nuevo === "cotizacion") first = { kind: "newdoc", type: "quote" };
    else if (nuevo === "propuesta") first = { kind: "newdoc", type: "proposal" };
    else if (params.id && params.s === "documentos") first = { kind: "doc", id: params.id };
    else if (params.id && params.s === "trabajo") first = { kind: "task", id: params.id };
    else if (params.id && params.s === "gastos") first = { kind: "expense", id: params.id };
    else if (params.id && params.s === "proyectos") first = { kind: "project", id: params.id };
    else if (params.id && params.s === "clientes") first = { kind: "customer", id: params.id };
    else if (nuevo === "cliente") first = { kind: "customerForm" };
    else if (params.clave) {
      const task = findTaskByKey(data, params.clave);
      if (task) first = { kind: "task", id: task.id };
    }
    if (first) setSheet(first);
  }

  useEffect(() => {
    if (!notice) return;
    toast.show({ label: notice, variant: "default" });
    clearNotice();
  }, [notice, clearNotice, toast]);

  const onRefresh = useCallback(async () => {
    setRefreshing(true);
    try {
      await refresh();
    } finally {
      setRefreshing(false);
    }
  }, [refresh]);

  const goBack = () => {
    void hapticTap();
    if (router.canGoBack()) router.back();
    else router.replace("/");
  };

  const running = runningEntry(data);
  const businessName = data?.settings.name || "Schwarck Developer";

  let body: JSX.Element;
  if (!available) {
    body = (
      <Widget>
        <EmptyCard
          icon="lock"
          title="Negocio es solo para el estudio"
          description="Aquí se llevan las facturas, gastos y horas del estudio. Entra con una cuenta del equipo para verlo."
        />
      </Widget>
    );
  } else if (source === "none" || (needsLogin && !data)) {
    body = <NgConnectPanel />;
  } else if (!data) {
    body = loading ? (
      <View className="-mx-3.5 h-[520px]">
        <PortalSkeleton topPadding={0} />
      </View>
    ) : (
      <Widget>
        <EmptyCard
          icon="cloud-slash"
          title="No se pudo cargar Negocio"
          description={error || "Revisa tu conexión y vuelve a intentarlo."}
          action={<PillButton label="Reintentar" size="sm" onPress={() => void onRefresh()} />}
        />
      </Widget>
    );
  } else {
    body = (
      <View className="gap-4">
        <NgPendingPhotoBanner onUse={() => setSheet({ kind: "expense", pending: true })} />
        {needsLogin ? <NgConnectPanel /> : null}
        {error ? (
          <HeroAlert status="danger" className="rounded-2xl">
            <HeroAlert.Indicator>
              <PortalIcon name="triangle-exclamation" size={16} color="#ff3b30" />
            </HeroAlert.Indicator>
            <HeroAlert.Content>
              <HeroAlert.Title className="text-[12.5px]">El panel no aceptó un cambio</HeroAlert.Title>
              <HeroAlert.Description className="text-[11.5px]">{error}</HeroAlert.Description>
            </HeroAlert.Content>
          </HeroAlert>
        ) : null}
        <Segment
          scrollable
          items={SECTIONS.map((s) => ({
            id: s.id,
            label: s.id === "horas" && running ? "Horas ●" : s.label,
          }))}
          value={section}
          onChange={(v) => {
            setSection(v as NgSection);
            scrollRef.current?.scrollTo({ y: 0, animated: false });
          }}
        />
        <Animated.View key={section} entering={FadeIn.duration(170)}>
          {section === "resumen" ? <ResumenSection data={data} /> : null}
          {section === "documentos" ? <DocumentosSection data={data} /> : null}
          {section === "clientes" ? <ClientesSection data={data} /> : null}
          {section === "gastos" ? <GastosSection data={data} /> : null}
          {section === "trabajo" ? <TrabajoSection data={data} /> : null}
          {section === "horas" ? <HorasSection data={data} /> : null}
          {section === "paginas" ? <PaginasSection data={data} /> : null}
          {section === "actividad" ? <ActividadSection data={data} /> : null}
        </Animated.View>
      </View>
    );
  }

  return (
    <NgUiProvider value={ui}>
      <View className="flex-1 bg-background">
        <ScrollShadow size={34} color={background} className="flex-1">
          <ScrollView
            ref={scrollRef}
            keyboardShouldPersistTaps="handled"
            showsVerticalScrollIndicator={false}
            refreshControl={
              source === "live" ? (
                <RefreshControl refreshing={refreshing} onRefresh={() => void onRefresh()} tintColor={accent} colors={[accent]} />
              ) : undefined
            }
            contentContainerStyle={{
              paddingTop: insets.top + 10,
              paddingBottom: insets.bottom + 48,
              paddingHorizontal: 14,
              gap: 16,
            }}
          >
            <View className="flex-row items-center gap-3">
              <ScalePressable
                onPress={goBack}
                scaleTo={0.92}
                accessibilityLabel="Volver"
                className="h-10 w-10 items-center justify-center rounded-full border border-border bg-surface-secondary"
              >
                <PortalIcon name="chevron-left" size={17} color={fg} />
              </ScalePressable>
              <View className="min-w-0 flex-1">
                <Text className="text-[11px] font-semibold uppercase tracking-[0.8px] text-muted" numberOfLines={1}>
                  {businessName}
                </Text>
                <Text className="text-[26px] font-bold leading-[30px] tracking-tight text-foreground">Negocio</Text>
              </View>
              {available ? (
                <ScalePressable
                  onPress={() => {
                    void hapticTap();
                    setMenuOpen(true);
                  }}
                  scaleTo={0.92}
                  accessibilityLabel="Opciones de Negocio"
                  className="h-10 w-10 items-center justify-center rounded-full border border-border bg-surface-secondary"
                >
                  <PortalIcon name="ellipsis" size={17} color={fg} />
                </ScalePressable>
              ) : null}
            </View>
            {available ? (
              <View className="-mt-2 flex-row items-center gap-2">
                <NgSyncChip />
              </View>
            ) : null}
            {body}
          </ScrollView>
        </ScrollShadow>

        <NegocioSheetHost sheet={sheet} />

        <HojaPresence presenceKey={menuOpen ? "menu" : null}>
        {menuOpen ? (
          <Hoja open onClose={() => setMenuOpen(false)} eyebrow="Negocio" title="Opciones" subtitle={source === "live" ? "Conectado a schwarckdev.com" : source === "demo" ? "Viendo datos de ejemplo" : "Sin conectar"}>
            <NgList>
              {[
                source === "live" ? (
                  <NgRow
                    key="sync"
                    icon="arrows-rotate-right"
                    title="Sincronizar ahora"
                    description={pending ? `${pending} cambio${pending === 1 ? "" : "s"} en cola` : "Trae lo último del panel"}
                    onPress={() => {
                      setMenuOpen(false);
                      void onRefresh();
                    }}
                  />
                ) : null,
                <NgRow
                  key="web"
                  icon="arrow-up-right-from-square"
                  title="Abrir el panel web"
                  description="Diseño de documentos, clientes, catálogo y ajustes"
                  onPress={() => void WebBrowser.openBrowserAsync(`${NEGOCIO_ORIGIN}/admin/negocio/`)}
                />,
                mode === "live" && source === "demo" ? (
                  <NgRow
                    key="real"
                    icon="briefcase"
                    title="Volver a conectar mis datos"
                    description="Salir de los datos de ejemplo"
                    onPress={() => {
                      setMenuOpen(false);
                      void previewDemo(false);
                    }}
                  />
                ) : null,
                source === "live" ? (
                  <NgRow
                    key="out"
                    icon="arrow-right-from-square"
                    color="#ff3b30"
                    title="Desconectar este teléfono"
                    description="Cierra la sesión del panel y borra la copia local"
                    onPress={() =>
                      confirmAction({
                        title: "Desconectar Negocio",
                        message: pending
                          ? `Hay ${pending} cambio${pending === 1 ? "" : "s"} sin enviar que se perderán.`
                          : "Podrás volver a conectarlo con la contraseña del panel.",
                        confirmLabel: "Desconectar",
                        onConfirm: async () => {
                          setMenuOpen(false);
                          await disconnect();
                        },
                      })
                    }
                  />
                ) : null,
              ].filter(Boolean)}
            </NgList>
          </Hoja>
        ) : null}
        </HojaPresence>
      </View>
    </NgUiProvider>
  );
}
