import { Tabs } from "expo-router";
import type { JSX } from "react";
import { View } from "react-native";

import { ProjectDock } from "@/components/PortalChrome";
import { PortalOverlays } from "@/components/PortalOverlays";

/**
 * Tres pestañas por proyecto: Inicio, Agenda y Empresa. Las rutas antiguas
 * (cronología, marketing, peticiones, recursos) siguen existiendo y llevan a su
 * sitio nuevo, así que los accesos directos de siempre funcionan.
 */
export default function TabsLayout(): JSX.Element {
  return (
    <View className="flex-1 bg-background">
      <Tabs
        screenOptions={{
          headerShown: false,
          sceneStyle: { backgroundColor: "transparent" },
          freezeOnBlur: true,
        }}
        tabBar={() => null}
      >
        <Tabs.Screen name="index" options={{ title: "Inicio" }} />
        <Tabs.Screen name="agenda" options={{ title: "Agenda" }} />
        <Tabs.Screen name="empresa" options={{ title: "Empresa" }} />
        <Tabs.Screen name="cronologia" options={{ href: null }} />
        <Tabs.Screen name="marketing" options={{ href: null }} />
        <Tabs.Screen name="peticiones" options={{ href: null }} />
        <Tabs.Screen name="recursos" options={{ href: null }} />
      </Tabs>
      <ProjectDock />
      <PortalOverlays />
    </View>
  );
}
