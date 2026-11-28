import { Ionicons } from "@expo/vector-icons";
import { Tabs } from "expo-router";
import { useThemeColor } from "heroui-native";
import type { ComponentProps, JSX } from "react";
import type { ColorValue } from "react-native";

import { usePortal } from "@/lib/portal-store";

type IoniconName = ComponentProps<typeof Ionicons>["name"];

function TabIcon({
  name,
  color,
  focused,
}: {
  name: IoniconName;
  color: ColorValue;
  focused: boolean;
}): JSX.Element {
  const iconColor = color === null || typeof color === "number" ? undefined : color;
  return <Ionicons name={name} size={focused ? 23 : 21} color={iconColor} />;
}

export default function TabsLayout(): JSX.Element {
  const { data } = usePortal();
  const surface = useThemeColor("surface");
  const border = useThemeColor("border");
  const accent = useThemeColor("accent");
  const muted = useThemeColor("muted");

  const pendingReview = (data?.content ?? []).filter(
    (c) => c.status === "review" && !c.client_verdict,
  ).length;
  const pendingTasks = (data?.tasks ?? []).filter((t) => t.status === "pending").length;

  return (
    <Tabs
      screenOptions={{
        headerShown: false,
        tabBarActiveTintColor: accent,
        tabBarInactiveTintColor: muted,
        tabBarStyle: {
          backgroundColor: surface,
          borderTopColor: border,
          borderTopWidth: 1,
          height: 62,
          paddingTop: 6,
          paddingBottom: 8,
        },
        tabBarLabelStyle: {
          fontSize: 10,
          fontWeight: "600",
        },
      }}
    >
      <Tabs.Screen
        name="index"
        options={{
          title: "Inicio",
          tabBarIcon: ({ color, focused }) => (
            <TabIcon name={focused ? "home" : "home-outline"} color={color} focused={focused} />
          ),
        }}
      />
      <Tabs.Screen
        name="cronologia"
        options={{
          title: "Cronología",
          tabBarIcon: ({ color, focused }) => (
            <TabIcon name={focused ? "time" : "time-outline"} color={color} focused={focused} />
          ),
        }}
      />
      <Tabs.Screen
        name="marketing"
        options={{
          title: "Marketing",
          tabBarBadge: pendingReview > 0 ? pendingReview : undefined,
          tabBarIcon: ({ color, focused }) => (
            <TabIcon
              name={focused ? "megaphone" : "megaphone-outline"}
              color={color}
              focused={focused}
            />
          ),
        }}
      />
      <Tabs.Screen
        name="recursos"
        options={{
          title: "Recursos",
          tabBarIcon: ({ color, focused }) => (
            <TabIcon name={focused ? "folder" : "folder-outline"} color={color} focused={focused} />
          ),
        }}
      />
      <Tabs.Screen
        name="peticiones"
        options={{
          title: "Peticiones",
          tabBarBadge: pendingTasks > 0 ? pendingTasks : undefined,
          tabBarIcon: ({ color, focused }) => (
            <TabIcon
              name={focused ? "checkbox" : "checkbox-outline"}
              color={color}
              focused={focused}
            />
          ),
        }}
      />
    </Tabs>
  );
}
