import { Stack } from "expo-router";
import { StatusBar } from "expo-status-bar";
import { HeroUINativeProvider, Spinner, useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useEffect } from "react";
import { Image, Text, View } from "react-native";
import { GestureHandlerRootView } from "react-native-gesture-handler";
import { useUniwind } from "uniwind";

import { AvisosBridge } from "@/components/Avisos";
import { RootToastBridge } from "@/components/PortalToast";
import { BiometricLockScreen } from "@/components/PortalUI";
import { UpdateModal } from "@/components/UpdateModal";
import { checkForUpdate } from "@/lib/app-updater";
import { NegocioProvider } from "@/lib/negocio-store";
import { PortalProvider, usePortal } from "@/lib/portal-store";
import LoginScreen from "./login";

import "../global.css";

const BRAND_ICON = require("../../assets/images/icon.png");

function AppShell(): JSX.Element {
  const { booting, authenticated, locked, unlockWithBiometrics } = usePortal();
  const { theme } = useUniwind();
  const bg = useThemeColor("background");

  useEffect(() => {
    if (!booting && authenticated && locked) {
      void unlockWithBiometrics();
    }
  }, [booting, authenticated, locked, unlockWithBiometrics]);

  useEffect(() => {
    if (!booting) {
      void checkForUpdate();
    }
  }, [booting]);

  const barStyle = theme === "dark" ? "light" : "dark";

  if (booting) {
    return (
      <View className="flex-1 items-center justify-center gap-4 bg-background px-6">
        <View className="h-16 w-16 overflow-hidden rounded-[22px] border border-border bg-[#050a0e]">
          <Image
            source={BRAND_ICON}
            style={{ width: "100%", height: "100%" }}
            resizeMode="cover"
          />
        </View>
        <View className="items-center gap-1.5">
          <Spinner size="sm" />
          <Text className="text-[12px] font-medium text-muted">Preparando tu portal…</Text>
        </View>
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
      <AvisosBridge />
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
        <Stack.Screen
          name="negocio"
          options={{
            animation: "slide_from_right",
          }}
        />
        <Stack.Screen
          name="pagina"
          options={{
            animation: "slide_from_right",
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
        <RootToastBridge />
        <PortalProvider>
          <NegocioProvider>
            <AppShell />
            <UpdateModal />
          </NegocioProvider>
        </PortalProvider>
      </HeroUINativeProvider>
    </GestureHandlerRootView>
  );
}
