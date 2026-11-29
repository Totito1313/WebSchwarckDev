import { Ionicons } from "@expo/vector-icons";
import { useThemeColor } from "heroui-native";
import type { JSX } from "react";
import { useState } from "react";
import { KeyboardAvoidingView, Platform, ScrollView, Text, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { FieldBox, PillButton, Widget } from "@/components/PortalUI";
import { usePortal } from "@/lib/portal-store";

export default function LoginScreen(): JSX.Element {
  const insets = useSafeAreaInsets();
  const { signIn, enterDemo } = usePortal();
  const accentFg = useThemeColor("accent-foreground");

  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  async function handleSubmit(): Promise<void> {
    if (!email.trim() || !password) {
      setErr("Escribe tu correo y contraseña.");
      return;
    }
    setErr(null);
    setSubmitting(true);
    try {
      await signIn(email, password);
    } catch (e) {
      setErr(e instanceof Error ? e.message : "No se pudo iniciar sesión.");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <KeyboardAvoidingView
      behavior={Platform.OS === "ios" ? "padding" : "height"}
      className="flex-1 bg-background"
    >
      <ScrollView
        contentContainerStyle={{
          flexGrow: 1,
          justifyContent: "center",
          paddingTop: insets.top + 24,
          paddingBottom: insets.bottom + 28,
          paddingHorizontal: 18,
        }}
        keyboardShouldPersistTaps="handled"
        showsVerticalScrollIndicator={false}
      >
        <View className="mx-auto w-full max-w-[390px] gap-5">
          <Widget bodyClassName="p-5 gap-5">
            <View className="flex-row items-center gap-3">
              <View className="h-11 w-11 items-center justify-center rounded-2xl bg-accent">
                <Ionicons name="sparkles" size={22} color={accentFg} />
              </View>
              <View>
                <Text className="text-[10.5px] font-semibold uppercase tracking-[0.8px] text-muted">
                  Portal de clientes
                </Text>
                <Text className="text-[22px] font-bold tracking-tight text-foreground">
                  Tu proyecto
                </Text>
              </View>
            </View>

            <Text className="text-[13.5px] leading-5 text-muted">
              Entra con el correo y la contraseña que te dio Schwarck.
            </Text>

            {err ? (
              <View className="rounded-2xl bg-danger/15 px-3.5 py-2.5">
                <Text className="text-[12.5px] font-medium text-danger">{err}</Text>
              </View>
            ) : null}

            <View className="gap-3.5">
              <FieldBox
                label="Correo"
                value={email}
                onChangeText={setEmail}
                placeholder="tu@correo.com"
                keyboardType="email-address"
                autoCapitalize="none"
                autoCorrect={false}
              />
              <FieldBox
                label="Contraseña"
                value={password}
                onChangeText={setPassword}
                placeholder="••••••••"
                secureTextEntry
                autoCapitalize="none"
                onSubmitEditing={() => void handleSubmit()}
              />
              <PillButton
                label={submitting ? "Entrando…" : "Entrar"}
                size="lg"
                disabled={submitting}
                className="mt-1 w-full"
                onPress={() => void handleSubmit()}
              />
            </View>

            <View className="gap-2.5 border-t border-border pt-4">
              <Text className="text-center text-[11.5px] text-muted">
                ¿Quieres probarlo primero sin cuenta?
              </Text>
              <View className="flex-row gap-2">
                <PillButton
                  label="Demo cliente"
                  variant="secondary"
                  size="sm"
                  className="flex-1"
                  onPress={() => enterDemo(false)}
                />
                <PillButton
                  label="Demo estudio"
                  variant="secondary"
                  size="sm"
                  className="flex-1"
                  onPress={() => enterDemo(true)}
                />
              </View>
            </View>
          </Widget>
        </View>
      </ScrollView>
    </KeyboardAvoidingView>
  );
}
