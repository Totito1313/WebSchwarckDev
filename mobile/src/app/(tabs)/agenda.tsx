import type { JSX } from "react";
import { View } from "react-native";

import { ProjectHeader } from "@/components/ProjectHeader";
import { ScreenEmbed } from "@/components/ScreenEmbed";
import CronologiaScreen from "@/screens/CronologiaScreen";

/** Agenda del proyecto: lo que pasa día a día (avances, anuncios, publicaciones y reuniones). */
export default function AgendaTab(): JSX.Element {
  return (
    <View className="flex-1 bg-background">
      <ProjectHeader title="Agenda" />
      <ScreenEmbed>
        <CronologiaScreen />
      </ScreenEmbed>
    </View>
  );
}
