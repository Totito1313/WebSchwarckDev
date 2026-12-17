import Constants from "expo-constants";
import {
  Alert as HeroAlert,
  Input,
  Label,
  ScrollShadow,
  Separator,
  TextField,
  useThemeColor,
} from "heroui-native";
import type { ComponentRef, JSX } from "react";
import { useRef, useState } from "react";
import {
  Image,
  KeyboardAvoidingView,
  Platform,
  Pressable,
  ScrollView,
  Text,
  View,
} from "react-native";
import type { TextInput } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { Bubble, PillButton, PortalIcon, ScalePressable, Widget } from "@/components/PortalUI";
import { usePortal } from "@/lib/portal-store";

const APP_VERSION = Constants.expoConfig?.version ?? "";

const BRAND_ICON = require("../../assets/images/icon.png");

export default function LoginScreen(): JSX.Element {
  const insets = useSafeAreaInsets();
  const { signIn, enterDemo } = usePortal();
  const muted = useThemeColor("muted");

  const passwordRef = useRef<ComponentRef<typeof TextInput>>(null);
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  async function handleSubmit(): Promise<void> {
    if (!email.trim() || !password) {
      setErr("Escribe tu correo y contraseña para continuar.");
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
      <ScrollShadow size={36} className="flex-1">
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
        <View className="mx-auto w-full max-w-[396px] gap-4">
          <Widget bodyClassName="p-5 gap-5">
            <View className="flex-row items-center gap-3.5">
              <View className="h-14 w-14 overflow-hidden rounded-[18px] border border-border bg-[#050a0e]">
                <Image
                  source={BRAND_ICON}
                  style={{ width: "100%", height: "100%" }}
                  resizeMode="cover"
                />
              </View>
              <View className="min-w-0 flex-1">
                <Text className="text-[10.5px] font-bold uppercase tracking-[0.9px] text-accent">
                  Schwarck · Portal
                </Text>
                <Text className="text-[23px] font-bold leading-[27px] tracking-tight text-foreground">
                  Tu proyecto
                </Text>
                <Text className="mt-0.5 text-[12px] text-muted">
                  Avances, calendario y entregas al día
                </Text>
              </View>
            </View>

            {err ? (
              <HeroAlert status="danger" className="rounded-2xl">
                <HeroAlert.Indicator>
                  <PortalIcon name="circle-exclamation" size={16} color="#ff3b30" />
                </HeroAlert.Indicator>
                <HeroAlert.Content>
                  <HeroAlert.Title className="text-[12.5px]">{err}</HeroAlert.Title>
                </HeroAlert.Content>
              </HeroAlert>
            ) : null}

            <View className="gap-3.5">
              <TextField isRequired isInvalid={Boolean(err)}>
                <Label className="text-[12px] font-semibold">Correo</Label>
                <View className="w-full justify-center">
                  <Input
                    variant="secondary"
                    value={email}
                    onChangeText={(v) => {
                      setEmail(v);
                      if (err) setErr(null);
                    }}
                    placeholder="tu@correo.com"
                    keyboardType="email-address"
                    autoCapitalize="none"
                    autoCorrect={false}
                    returnKeyType="next"
                    onSubmitEditing={() => passwordRef.current?.focus()}
                    className="rounded-2xl border border-border pl-10 pr-3.5 text-[14px]"
                  />
                  <View pointerEvents="none" className="absolute left-3.5">
                    <PortalIcon name="envelope" size={16} color={muted} />
                  </View>
                </View>
              </TextField>

              <TextField isRequired isInvalid={Boolean(err)}>
                <Label className="text-[12px] font-semibold">Contraseña</Label>
                <View className="w-full justify-center">
                  <Input
                    ref={passwordRef}
                    variant="secondary"
                    value={password}
                    onChangeText={(v) => {
                      setPassword(v);
                      if (err) setErr(null);
                    }}
                    placeholder="••••••••"
                    secureTextEntry={!showPassword}
                    autoCapitalize="none"
                    returnKeyType="done"
                    onSubmitEditing={() => void handleSubmit()}
                    className="rounded-2xl border border-border pl-10 pr-11 text-[14px]"
                  />
                  <View pointerEvents="none" className="absolute left-3.5">
                    <PortalIcon name="lock" size={16} color={muted} />
                  </View>
                  <Pressable
                    onPress={() => setShowPassword((v) => !v)}
                    accessibilityRole="button"
                    accessibilityLabel={showPassword ? "Ocultar contraseña" : "Ver contraseña"}
                    className="absolute right-1.5 h-9 w-9 items-center justify-center rounded-full"
                  >
                    <PortalIcon
                      name={showPassword ? "eye-slash" : "eye"}
                      size={17}
                      color={muted}
                    />
                  </Pressable>
                </View>
              </TextField>

              <PillButton
                label={submitting ? "Entrando…" : "Entrar al portal"}
                icon="arrow-forward"
                size="lg"
                isLoading={submitting}
                className="mt-1 w-full"
                onPress={() => void handleSubmit()}
              />
            </View>

            <Separator />

            <View className="gap-2.5">
              <Text className="text-center text-[11.5px] font-medium text-muted">
                O explora el portal sin cuenta
              </Text>
              <View className="flex-row gap-2">
                <ScalePressable
                  onPress={() => enterDemo(false)}
                  className="flex-1 flex-row items-center gap-2.5 rounded-2xl border border-border bg-surface-secondary p-2.5"
                >
                  <Bubble icon="person-outline" color="#00b8d4" size={32} />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[12.5px] font-semibold text-foreground" numberOfLines={1}>
                      Cliente
                    </Text>
                    <Text className="text-[10.5px] text-muted" numberOfLines={1}>
                      Vista cliente
                    </Text>
                  </View>
                </ScalePressable>

                <ScalePressable
                  onPress={() => enterDemo(true)}
                  className="flex-1 flex-row items-center gap-2.5 rounded-2xl border border-border bg-surface-secondary p-2.5"
                >
                  <Bubble icon="briefcase-outline" color="#9c27b0" size={32} />
                  <View className="min-w-0 flex-1">
                    <Text className="text-[12.5px] font-semibold text-foreground" numberOfLines={1}>
                      Estudio
                    </Text>
                    <Text className="text-[10.5px] text-muted" numberOfLines={1}>
                      Vista equipo
                    </Text>
                  </View>
                </ScalePressable>
              </View>
            </View>
          </Widget>

          <Text className="text-center text-[11px] text-muted">
            Schwarck Developer · versión {APP_VERSION}
          </Text>
        </View>
        </ScrollView>
      </ScrollShadow>
    </KeyboardAvoidingView>
  );
}
