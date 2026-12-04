import { useLocalSearchParams } from "expo-router";
import type { JSX } from "react";
import { useState } from "react";
import { View } from "react-native";

import { ProjectHeader } from "@/components/ProjectHeader";
import { ScreenEmbed } from "@/components/ScreenEmbed";
import { SwipeableTabs } from "@/components/SwipeableTabs";
import { usePortal } from "@/lib/portal-store";
import MarcaScreen from "@/screens/MarcaScreen";
import MarketingScreen from "@/screens/MarketingScreen";
import PeticionesScreen from "@/screens/PeticionesScreen";
import RecursosScreen from "@/screens/RecursosScreen";

const TABS = ["marketing", "peticiones", "documentos", "marca"] as const;

/**
 * Empresa: lo de cada proyecto que no es el día a día, en pestañas que se
 * deslizan (Marketing, Peticiones, Documentos e Identidad de marca), bajo la
 * cabecera del proyecto.
 */
export default function EmpresaTab(): JSX.Element {
  const params = useLocalSearchParams<{ tab?: string }>();
  const { data, studio, can } = usePortal();
  const wanted = TABS.includes(params.tab as (typeof TABS)[number]) ? String(params.tab) : "marketing";
  const [tab, setTab] = useState(wanted);
  // Si llega otra pestaña por la ruta (un acceso directo), se va a ella.
  const [seen, setSeen] = useState(params.tab);
  if (params.tab !== seen) {
    setSeen(params.tab);
    if (params.tab && TABS.includes(params.tab as (typeof TABS)[number])) setTab(params.tab);
  }

  const showMarketing = can("content.view") || can("metrics.view") || can("leads.view");
  const showPeticiones = can("tasks.view");
  const showDocumentos = can("resources.view") || can("docs.view");

  const marketingBadge = studio
    ? (data?.content ?? []).filter((c) => c.client_verdict === "changes" || c.client_verdict === "rejected").length
    : can("content.view") && can("content.approve")
      ? (data?.content ?? []).filter((c) => c.status === "review" && !c.client_verdict).length
      : 0;
  const tasksBadge = studio
    ? (data?.tasks ?? []).filter((t) => t.status === "submitted").length +
      (data?.submissions ?? []).filter((s) => !s.seen_at && !s.task_id).length
    : showPeticiones
      ? (data?.tasks ?? []).filter((t) => t.status === "pending").length
      : 0;

  const tabs = [
    ...(showMarketing
      ? [
          {
            value: "marketing",
            label: "Marketing",
            icon: "chart-column" as const,
            badge: marketingBadge,
            render: () => (
              <ScreenEmbed>
                <MarketingScreen />
              </ScreenEmbed>
            ),
          },
        ]
      : []),
    ...(showPeticiones
      ? [
          {
            value: "peticiones",
            label: "Peticiones",
            icon: "tray" as const,
            badge: tasksBadge,
            render: () => (
              <ScreenEmbed>
                <PeticionesScreen />
              </ScreenEmbed>
            ),
          },
        ]
      : []),
    ...(showDocumentos
      ? [
          {
            value: "documentos",
            label: "Documentos",
            icon: "folder" as const,
            render: () => (
              <ScreenEmbed>
                <RecursosScreen />
              </ScreenEmbed>
            ),
          },
        ]
      : []),
    {
      value: "marca",
      label: "Identidad de marca",
      icon: "palette" as const,
      render: () => (
        <ScreenEmbed>
          <MarcaScreen />
        </ScreenEmbed>
      ),
    },
  ];

  const activeTab = tabs.some((t) => t.value === tab) ? tab : (tabs[0]?.value ?? "marca");

  return (
    <View className="flex-1 bg-background">
      <SwipeableTabs
        header={<ProjectHeader title="Empresa" />}
        value={activeTab}
        onValueChange={setTab}
        variant="secondary"
        tabs={tabs}
      />
    </View>
  );
}
