// Negocio del estudio en el teléfono: el mismo panel de schwarckdev.com/admin/negocio
// (facturas, gastos, proyectos, tareas y horas) con ergonomía móvil.

import * as WebBrowser from "expo-web-browser";
import { useLocalSearchParams, useRouter } from "expo-router";
import { Alert as HeroAlert, ScrollShadow, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useCallback, useEffect, useMemo, useState } from "react";

import { RefreshControl, ScrollView, Text, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import {
  ActividadSection,
  DocumentosSection,
  GastosSection,
  HorasSection,
  ResumenSection,
  TrabajoSection,
} from "@/components/negocio/NegocioSections";
import { CalendarioSection } from "@/components/negocio/NegocioCalendario";
import { CobrosSection } from "@/components/negocio/NegocioCobros";
import { MiNegocioSection } from "@/components/negocio/NegocioAjustes";
import { SpaceFilterBar, activeSpaceFilter } from "@/components/negocio/NegocioSistema";
import { filterBySpace } from "@/lib/negocio-ajustes";
import { HojaPresence } from "@/components/HojaPresence";
import { ClientesSection } from "@/components/negocio/NegocioClients";
import { LeadsSection } from "@/components/negocio/NegocioLeads";
import { MarketingSection } from "@/components/negocio/NegocioMarketing";
import { PaginasSection } from "@/components/negocio/NegocioPages";
import { PortalesSection } from "@/components/negocio/NegocioPortales";
import { NegocioSheetHost } from "@/components/negocio/NegocioSheets";
import {
  NgConnectPanel,
  NgList,
  NgPendingPhotoBanner,
  NgRow,
  NgSyncChip,
  NgUiProvider,
} from "@/components/negocio/NegocioKit";
import type { NgAjustesTab, NgSheet } from "@/components/negocio/NegocioKit";
import {
  EmptyCard,
  Hoja,
  PillButton,
  PortalIcon,
  PortalSkeleton,
  ScalePressable,
  Widget,
  confirmAction,
} from "@/components/PortalUI";
import type { PortalIconName } from "@/components/PortalIcon";
import { SwipeableTabs } from "@/components/SwipeableTabs";
import { findTaskByKey, runningEntry } from "@/lib/negocio-calc";
import { NEGOCIO_ORIGIN, useNegocio, useNegocioSync } from "@/lib/negocio-store";
import type { NgSection } from "@/lib/negocio-types";
import { hapticTap, usePortal } from "@/lib/portal-store";
import { useToast } from "@/components/PortalToast";

const SECTIONS: { id: NgSection; label: string; icon: PortalIconName }[] = [
  { id: "resumen", label: "Resumen", icon: "chart-column" },
  { id: "calendario", label: "Calendario", icon: "calendar" },
  { id: "documentos", label: "Documentos", icon: "file-text" },
  { id: "cobros", label: "Cobros", icon: "circle-dollar" },
  { id: "clientes", label: "Clientes", icon: "persons" },
  { id: "leads", label: "Leads", icon: "funnel" },
  { id: "marketing", label: "Marketing", icon: "megaphone" },
  { id: "gastos", label: "Gastos", icon: "receipt" },
  { id: "trabajo", label: "Trabajo", icon: "list-check" },
  { id: "horas", label: "Horas", icon: "stopwatch" },
  { id: "paginas", label: "Páginas", icon: "layout-cells-large" },
  { id: "portales", label: "Portales", icon: "globe" },
  { id: "actividad", label: "Actividad", icon: "list-timeline" },
  { id: "minegocio", label: "Mi negocio", icon: "gear" },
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
    refresh,
    syncPortalsNow,
    disconnect,
    previewDemo,
    spaceFilter,
  } = useNegocio();
  // Lo que se ve con el espacio elegido (como el escritorio); las hojas usan todo.
  const activeSpace = activeSpaceFilter(data, spaceFilter);
  const view = useMemo(() => (data ? filterBySpace(data, activeSpace) : null), [data, activeSpace]);
  const { notice, clearNotice, pending } = useNegocioSync();

  const [section, setSection] = useState<NgSection>(isSection(params.s) ? params.s : "resumen");
  const [sheet, setSheet] = useState<NgSheet | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  // Qué atajo de la ruta ya se atendió: si llega otro con la pantalla abierta, también se abre.
  const paramsKey = [params.s, params.nuevo, params.id, params.clave].map((v) => v || "").join("|");
  const [handledParams, setHandledParams] = useState<string | null>(null);

  const ui = useMemo(
    () => ({
      open: (next: NgSheet) => setSheet(next),
      close: () => setSheet(null),
      goSection: (next: NgSection) => {
        void hapticTap();
        setSection(next);
      },
    }),
    [],
  );

  // Atajos que llegan desde la paleta de comandos, el Inicio o un enlace (/negocio?nuevo=gasto):
  // cada uno se resuelve una sola vez, en cuanto hay datos.
  if (data && handledParams !== paramsKey) {
    if (handledParams !== null && isSection(params.s)) setSection(params.s);
    setHandledParams(paramsKey);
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
    else if (params.id && params.s === "trabajo") {
      first = data.projects.some((p) => p.id === params.id)
        ? { kind: "project", id: params.id }
        : { kind: "task", id: params.id };
    } else if (params.id && params.s === "gastos") first = { kind: "expense", id: params.id };
    else if (params.id && params.s === "proyectos") first = { kind: "project", id: params.id };
    else if (params.id && params.s === "clientes") first = { kind: "customer", id: params.id };
    else if (nuevo === "cliente") first = { kind: "customerForm" };
    else if (nuevo === "lead") first = { kind: "lead" };
    else if (params.id && params.s === "leads") first = { kind: "lead", id: params.id };
    else if (nuevo === "publicacion") first = { kind: "post" };
    else if (nuevo === "campana") first = { kind: "campaign" };
    else if (nuevo === "marca") first = { kind: "brand" };
    else if (params.id && params.s === "marketing") {
      // El mismo enlace abre una campaña, una marca o una publicación.
      const pid = params.id;
      first = data.campaigns.some((c) => c.id === pid)
        ? { kind: "campaign", id: pid }
        : data.brands.some((b) => b.id === pid)
          ? { kind: "brand", id: pid }
          : { kind: "post", id: pid };
    }
    else if (params.id && params.s === "minegocio") first = { kind: "ajustes", tab: params.id as NgAjustesTab };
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
      if (source === "live") void syncPortalsNow();
    } finally {
      setRefreshing(false);
    }
  }, [refresh, source, syncPortalsNow]);

  const goBack = () => {
    void hapticTap();
    if (router.canGoBack()) router.back();
    else router.replace("/");
  };

  const running = runningEntry(data);
  const businessName = data?.settings.name || "Schwarck Developer";

  const refreshControl =
    source === "live" ? (
      <RefreshControl
        refreshing={refreshing}
        onRefresh={() => void onRefresh()}
        tintColor={accent}
        colors={[accent]}
      />
    ) : undefined;

  const header = (
    <View style={{ paddingTop: insets.top + 10 }} className="gap-2 px-3.5 pb-1">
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
        <View className="flex-row items-center gap-2">
          <NgSyncChip />
        </View>
      ) : null}
      {data ? <SpaceFilterBar data={data} /> : null}
    </View>
  );

  // Sin datos (sin acceso, sin conectar, cargando o con error): una sola pantalla.
  let fallback: JSX.Element | null = null;
  if (!available) {
    fallback = (
      <Widget>
        <EmptyCard
          icon="lock"
          title="Negocio es solo para el estudio"
          description="Aquí se llevan las facturas, gastos y horas del estudio. Entra con una cuenta del equipo para verlo."
        />
      </Widget>
    );
  } else if (source === "none" || (needsLogin && !data)) {
    fallback = <NgConnectPanel />;
  } else if (!data) {
    fallback = loading ? (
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
  }

  /** Cada sección se desplaza por su cuenta (y se tira hacia abajo para sincronizar). */
  const page = (node: JSX.Element) => (
    <ScrollShadow size={30} color={background} className="flex-1">
      <ScrollView
        keyboardShouldPersistTaps="handled"
        showsVerticalScrollIndicator={false}
        refreshControl={refreshControl}
        contentContainerStyle={{
          paddingTop: 14,
          paddingBottom: insets.bottom + 48,
          paddingHorizontal: 14,
          gap: 16,
        }}
      >
        {node}
      </ScrollView>
    </ScrollShadow>
  );

  const sectionNode = (id: NgSection): JSX.Element | null => {
    if (!view) return null;
    const data = view;
    if (id === "resumen") return <ResumenSection data={data} />;
    if (id === "calendario") return <CalendarioSection data={data} />;
    if (id === "documentos") return <DocumentosSection data={data} />;
    if (id === "cobros") return <CobrosSection data={data} />;
    if (id === "minegocio") return <MiNegocioSection data={data} />;
    if (id === "clientes") return <ClientesSection data={data} />;
    if (id === "leads") return <LeadsSection data={data} />;
    if (id === "marketing") return <MarketingSection data={data} />;
    if (id === "gastos") return <GastosSection data={data} />;
    if (id === "trabajo") return <TrabajoSection data={data} />;
    if (id === "horas") return <HorasSection data={data} />;
    if (id === "paginas") return <PaginasSection data={data} />;
    if (id === "portales") return <PortalesSection data={data} />;
    return <ActividadSection data={data} />;
  };

  return (
    <NgUiProvider value={ui}>
      <View className="flex-1 bg-background">
        {fallback ? (
          <ScrollShadow size={34} color={background} className="flex-1">
            <ScrollView
              keyboardShouldPersistTaps="handled"
              showsVerticalScrollIndicator={false}
              refreshControl={refreshControl}
              contentContainerStyle={{ paddingBottom: insets.bottom + 48, gap: 16 }}
            >
              {header}
              <View className="px-3.5">{fallback}</View>
            </ScrollView>
          </ScrollShadow>
        ) : (
          <SwipeableTabs
            value={section}
            onValueChange={(v) => setSection(v as NgSection)}
            header={
              <View className="pb-2">
                {header}
                <View className="gap-3 px-3.5 pt-1">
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
                </View>
              </View>
            }
            tabs={SECTIONS.map((s) => ({
              value: s.id,
              label: s.id === "horas" && running ? "Horas ●" : s.label,
              icon: s.icon,
              // El calendario tiene su propio desplazamiento: dentro de otro no se podría arrastrar.
              render: () => (s.id === "calendario" ? (sectionNode(s.id) ?? <View />) : page(sectionNode(s.id) ?? <View />)),
            }))}
          />
        )}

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
                source === "live" ? (
                  <NgRow
                    key="bridge"
                    icon="globe"
                    title="Sincronizar con portales"
                    description="Proyectos, hitos, documentos y datos de clientes"
                    onPress={() => {
                      setMenuOpen(false);
                      void syncPortalsNow({ customers: true }).then((res) => {
                        if (!res) {
                          toast.show({ label: "Inicia sesión del estudio para sincronizar.", variant: "default" });
                          return;
                        }
                        if (res.error) {
                          toast.show({ label: res.error, variant: "danger" });
                          return;
                        }
                        const parts = [
                          res.projects ? `${res.projects} proy.` : "",
                          res.milestones ? `${res.milestones} hitos` : "",
                          res.docs ? `${res.docs} docs` : "",
                          res.toPortal + res.toNegocio ? `${res.toPortal + res.toNegocio} datos` : "",
                        ].filter(Boolean);
                        toast.show({
                          label: parts.length ? `Portales al día: ${parts.join(" · ")}` : "Todos los portales ya estaban al día.",
                          variant: "success",
                        });
                      });
                    }}
                  />
                ) : null,
                <NgRow
                  key="web"
                  icon="arrow-up-right-from-square"
                  title="Abrir el panel web"
                  description="Tus apps, Google Play y el sitio web"
                  onPress={() => void WebBrowser.openBrowserAsync(`${NEGOCIO_ORIGIN}/admin/`)}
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
