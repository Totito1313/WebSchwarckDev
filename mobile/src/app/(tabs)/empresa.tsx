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
  const { data, studio } = usePortal();
  const wanted = TABS.includes(params.tab as (typeof TABS)[number]) ? String(params.tab) : "marketing";
  const [tab, setTab] = useState(wanted);
  // Si llega otra pestaña por la ruta (un acceso directo), se va a ella.
  const [seen, setSeen] = useState(params.tab);
  if (params.tab !== seen) {
    setSeen(params.tab);
    if (params.tab && TABS.includes(params.tab as (typeof TABS)[number])) setTab(params.tab);
  }

  const marketingBadge = studio
    ? (data?.content ?? []).filter((c) => c.client_verdict === "changes" || c.client_verdict === "rejected").length
    : (data?.content ?? []).filter((c) => c.status === "review" && !c.client_verdict).length;
  const tasksBadge = studio
    ? (data?.tasks ?? []).filter((t) => t.status === "submitted").length +
      (data?.submissions ?? []).filter((s) => !s.seen_at && !s.task_id).length
    : (data?.tasks ?? []).filter((t) => t.status === "pending").length;

  return (
    <View className="flex-1 bg-background">
      <SwipeableTabs
        header={<ProjectHeader title="Empresa" />}
        value={tab}
        onValueChange={setTab}
        variant="secondary"
        tabs={[
          {
            value: "marketing",
            label: "Marketing",
            icon: "chart-column",
            badge: marketingBadge,
            content: (
              <ScreenEmbed>
                <MarketingScreen />
              </ScreenEmbed>
            ),
          },
          {
            value: "peticiones",
            label: "Peticiones",
            icon: "tray",
            badge: tasksBadge,
            content: (
              <ScreenEmbed>
                <PeticionesScreen />
              </ScreenEmbed>
            ),
          },
          {
            value: "documentos",
            label: "Documentos",
            icon: "folder",
            content: (
              <ScreenEmbed>
                <RecursosScreen />
              </ScreenEmbed>
            ),
          },
          {
            value: "marca",
            label: "Identidad de marca",
            icon: "palette",
            content: (
              <ScreenEmbed>
                <MarcaScreen />
              </ScreenEmbed>
            ),
          },
        ]}
      />
    </View>
  );
}
