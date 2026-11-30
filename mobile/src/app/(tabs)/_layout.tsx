import { BlurTargetView } from "expo-blur";
import { Tabs } from "expo-router";
import type { ComponentRef, JSX } from "react";
import { useRef } from "react";
import { View } from "react-native";

import { BlurTargetProvider } from "@/components/BlurSurface";
import { ProjectDock } from "@/components/PortalChrome";
import { PortalOverlays } from "@/components/PortalOverlays";

/**
 * Tres pestañas por proyecto: Inicio, Agenda y Empresa. Las rutas antiguas
 * (cronología, marketing, peticiones, recursos) siguen existiendo y llevan a su
 * sitio nuevo, así que los accesos directos de siempre funcionan.
 *
 * La barra va fuera del navegador: en Android el desenfoque necesita saber qué
 * vista desenfocar (BlurTargetView), y la barra no puede estar dentro de ella.
 */
export default function TabsLayout(): JSX.Element {
  const blurTarget = useRef<ComponentRef<typeof View>>(null);
  return (
    <BlurTargetProvider target={blurTarget}>
      <View className="flex-1 bg-background">
        <BlurTargetView ref={blurTarget} style={{ flex: 1 }} className="bg-background">
          <Tabs
            screenOptions={{
              headerShown: false,
              sceneStyle: { backgroundColor: "transparent" },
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
        </BlurTargetView>
        <ProjectDock />
        <PortalOverlays />
      </View>
    </BlurTargetProvider>
  );
}
