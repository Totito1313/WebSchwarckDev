import { Stack } from "expo-router";
import { StatusBar } from "expo-status-bar";
import { HeroUINativeProvider, Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect } from "react";
import { Text, View } from "react-native";
import { GestureHandlerRootView } from "react-native-gesture-handler";
import { useUniwind } from "uniwind";

import { BiometricLockScreen } from "@/components/PortalUI";
import { PortalProvider, usePortal } from "@/lib/portal-store";
import LoginScreen from "./login";

import "../global.css";

function AppShell(): JSX.Element {
  const { booting, authenticated, locked, unlockWithBiometrics } = usePortal();
  const { theme } = useUniwind();
  const bg = useThemeColor("background");

  useEffect(() => {
    if (!booting && authenticated && locked) {
      void unlockWithBiometrics();
    }
  }, [booting, authenticated, locked, unlockWithBiometrics]);

  const barStyle = theme === "dark" ? "light" : "dark";

  if (booting) {
    return (
      <View className="flex-1 items-center justify-center gap-3 bg-background">
        <Spinner size="lg" />
        <Text className="text-xs text-muted">Cargando tu portal…</Text>
        <StatusBar style={barStyle} />
      </View>
    );
  }

  if (!authenticated) {
    return (
      <>
        <LoginScreen />
        <StatusBar style={barStyle} />
      </>
    );
  }

  if (locked) {
    return (
      <>
        <BiometricLockScreen />
        <StatusBar style={barStyle} />
      </>
    );
  }

  return (
    <>
      <Stack
        screenOptions={{
          headerShown: false,
          contentStyle: { backgroundColor: bg },
        }}
      >
        <Stack.Screen name="(tabs)" />
        <Stack.Screen
          name="perfil"
          options={{
            presentation: "modal",
            animation: "slide_from_bottom",
          }}
        />
      </Stack>
      <StatusBar style={barStyle} />
    </>
  );
}

export default function RootLayout(): JSX.Element {
  return (
    <GestureHandlerRootView style={{ flex: 1 }}>
      <HeroUINativeProvider>
        <PortalProvider>
          <AppShell />
        </PortalProvider>
      </HeroUINativeProvider>
    </GestureHandlerRootView>
  );
}
