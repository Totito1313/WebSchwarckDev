import { Ionicons } from "@expo/vector-icons";
import {
  Alert,
  Button,
  FieldError,
  Input,
  Label,
  Separator,
  Spinner,
  TextField,
  useThemeColor,
} from "heroui-native";
import type { JSX } from "react";
import { useState } from "react";
import { KeyboardAvoidingView, Platform, ScrollView, Text, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { Widget } from "@/components/PortalUI";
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
      setErr("Ingresa tu correo y contraseña.");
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
          paddingHorizontal: 20,
        }}
        keyboardShouldPersistTaps="handled"
        showsVerticalScrollIndicator={false}
      >
        <View className="mx-auto w-full max-w-[400px] gap-6">
          <View className="items-center gap-3">
            <View className="h-14 w-14 items-center justify-center rounded-2xl bg-accent">
              <Ionicons name="sparkles" size={26} color={accentFg} />
            </View>
            <View className="items-center gap-1">
              <Text className="text-2xl font-bold tracking-tight text-foreground">
                Schwarck · Mi proyecto
              </Text>
              <Text className="text-center text-xs leading-5 text-muted">
                Avances diarios, aprobaciones de marketing, documentos y entregas en tiempo real.
              </Text>
            </View>
          </View>

          <Widget title="Iniciar sesión" subtitle="Usa la cuenta de tu portal o del estudio">
            <View className="gap-4">
              {err ? (
                <Alert status="danger">
                  <Alert.Indicator />
                  <Alert.Content>
                    <Alert.Title>No pudimos entrar</Alert.Title>
                    <Alert.Description>{err}</Alert.Description>
                  </Alert.Content>
                </Alert>
              ) : null}

              <TextField isRequired>
                <Label>Correo electrónico</Label>
                <Input
                  value={email}
                  onChangeText={setEmail}
                  placeholder="tu@negocio.com"
                  keyboardType="email-address"
                  autoCapitalize="none"
                  autoCorrect={false}
                  textContentType="emailAddress"
                  returnKeyType="next"
                />
              </TextField>

              <TextField isRequired isInvalid={Boolean(err)}>
                <Label>Contraseña</Label>
                <Input
                  value={password}
                  onChangeText={setPassword}
                  placeholder="••••••••"
                  secureTextEntry
                  autoCapitalize="none"
                  textContentType="password"
                  returnKeyType="done"
                  onSubmitEditing={() => void handleSubmit()}
                />
                {err ? <FieldError>{err}</FieldError> : null}
              </TextField>

              <Button
                variant="primary"
                size="lg"
                isDisabled={submitting}
                onPress={() => void handleSubmit()}
                className="mt-1 w-full"
              >
                {submitting ? <Spinner size="sm" /> : null}
                <Button.Label>{submitting ? "Entrando…" : "Entrar al portal"}</Button.Label>
              </Button>
            </View>
          </Widget>

          <View className="gap-3">
            <View className="flex-row items-center gap-3 px-2">
              <Separator className="flex-1" />
              <Text className="text-[11px] font-medium text-muted">Vista previa sin cuenta</Text>
              <Separator className="flex-1" />
            </View>

            <View className="flex-row gap-2.5">
              <Button
                variant="secondary"
                size="md"
                className="flex-1"
                onPress={() => enterDemo(false)}
              >
                <Button.Label>Demo cliente</Button.Label>
              </Button>
              <Button
                variant="tertiary"
                size="md"
                className="flex-1"
                onPress={() => enterDemo(true)}
              >
                <Button.Label>Demo estudio</Button.Label>
              </Button>
            </View>
          </View>
        </View>
      </ScrollView>
    </KeyboardAvoidingView>
  );
}
