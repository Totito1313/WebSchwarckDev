import { Tabs } from "expo-router";
import type { JSX } from "react";
import { View } from "react-native";

import { FloatingBottomDock } from "@/components/PortalChrome";
import { PortalOverlays } from "@/components/PortalOverlays";

export default function TabsLayout(): JSX.Element {
  return (
    <View className="flex-1 bg-background">
      <Tabs
        screenOptions={{
          headerShown: false,
          sceneStyle: { backgroundColor: "transparent" },
        }}
        tabBar={(props) => <FloatingBottomDock {...props} />}
      >
        <Tabs.Screen name="index" options={{ title: "Inicio" }} />
        <Tabs.Screen name="cronologia" options={{ title: "Cronología" }} />
        <Tabs.Screen name="marketing" options={{ title: "Marketing" }} />
        <Tabs.Screen name="recursos" options={{ title: "Recursos" }} />
        <Tabs.Screen name="peticiones" options={{ title: "Peticiones" }} />
      </Tabs>
      <PortalOverlays />
    </View>
  );
}
