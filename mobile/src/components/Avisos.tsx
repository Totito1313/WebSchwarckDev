// Los avisos del teléfono en pantalla: el puente que los mantiene al día mientras la app
// está abierta (AvisosBridge) y sus ajustes en el perfil (AvisosPanel).

import AsyncStorage from "@react-native-async-storage/async-storage";
import { useRouter } from "expo-router";
import type { Href } from "expo-router";
import type { JSX } from "react";
import { useCallback, useEffect, useRef, useState } from "react";
import { AppState, Text, View } from "react-native";

import { useToast } from "@/components/PortalToast";
import { Bubble, HorizontalScrollShadow, PillButton, SwitchRow, TagPill } from "@/components/PortalUI";
import { registerSignOutCleanup } from "@/lib/auth-cleanup";
import {
  DEFAULT_AVISOS,
  askAvisos,
  avisosPermission,
  checkAvisos,
  clearAvisos,
  onAvisoTap,
  readAvisosPrefs,
  saveAvisosPrefs,
  scheduleMeetings,
  scheduleMornings,
  syncAvisosTask,
  testAviso,
} from "@/lib/avisos";
import type { AvisoTap, AvisosPermission, AvisosPrefs } from "@/lib/avisos";
import { phoneIsLive } from "@/lib/push";
import { useNegocio } from "@/lib/negocio-store";
import { useOpenTarget } from "@/lib/open-target";
import { hapticSuccess, usePortal } from "@/lib/portal-store";

const ASKED_KEY = "schwarck:mobile:avisos-preguntado:v1";

/** Vive dentro de la app ya abierta (con sesión y sin bloqueo). No pinta nada. */
export function AvisosBridge(): null {
  const { mode, studio, data, openOverlay } = usePortal();
  const { data: ng, source } = useNegocio();
  const openTarget = useOpenTarget();
  const router = useRouter();
  const live = mode === "live";

  // El permiso se pide una sola vez, con la app ya a la vista; después se cambia en el perfil.
  useEffect(() => {
    if (!live) return undefined;
    const t = setTimeout(() => {
      void (async () => {
        if ((await avisosPermission()) === "ask" && !(await AsyncStorage.getItem(ASKED_KEY))) {
          await AsyncStorage.setItem(ASKED_KEY, "1");
          await askAvisos();
        }
        await syncAvisosTask();
        await checkAvisos({ quiet: true });
      })().catch(() => {});
    }, 2500);
    return () => clearTimeout(t);
  }, [live]);

  // Lo que se vio con la app abierta no debe sonar después: se apunta cada vez que
  // cambian los datos y, por si acaso, al salir.
  useEffect(() => {
    if (!live || !data) return undefined;
    const t = setTimeout(() => void checkAvisos({ quiet: true }).catch(() => {}), 10_000);
    return () => clearTimeout(t);
  }, [live, data]);
  useEffect(() => {
    if (!live) return undefined;
    const sub = AppState.addEventListener("change", (s) => {
      if (s === "background") void checkAvisos({ quiet: true }).catch(() => {});
    });
    return () => sub.remove();
  }, [live]);

  useEffect(() => {
    if (!live || !studio || source !== "live") return undefined;
    const t = setTimeout(() => void scheduleMornings(ng).catch(() => {}), 4000);
    return () => clearTimeout(t);
  }, [live, studio, source, ng]);

  const meetings = data?.meetings;
  const clientId = data?.client.id;
  useEffect(() => {
    if (!live || !meetings || !clientId) return undefined;
    const t = setTimeout(() => void scheduleMeetings(meetings, clientId).catch(() => {}), 2000);
    return () => clearTimeout(t);
  }, [live, meetings, clientId]);

  useEffect(() => registerSignOutCleanup(clearAvisos), []);

  const tap = useRef<(t: AvisoTap) => void>(() => {});
  useEffect(() => {
    tap.current = (t) => {
      if (t.target) void openTarget(t.target);
      else if (t.open === "calendario") router.push({ pathname: "/negocio", params: { s: "calendario" } } as unknown as Href);
      else openOverlay({ type: "notificaciones" });
    };
  });
  useEffect(() => onAvisoTap((t) => tap.current(t)), []);
  return null;
}

const MORNINGS = ["07:30", "08:30", "09:30", "10:30"];
const MEETINGS: [number, string][] = [[0, "Sin aviso"], [15, "15 min antes"], [60, "1 hora antes"], [1440, "El día antes"]];
const STATE: Record<AvisosPermission, { title: string; text: string; color: string; icon: "bell" | "bell-slash" }> = {
  on: { title: "Permitidos en este teléfono", text: "Llegan aunque la app esté cerrada, con unos minutos de margen.", color: "#34c759", icon: "bell" },
  ask: { title: "Falta tu permiso", text: "Actívalos para enterarte sin abrir la app.", color: "#ff9800", icon: "bell-slash" },
  blocked: { title: "Bloqueados por el teléfono", text: "Ábrelos en los ajustes de la app, en Notificaciones.", color: "#ff3b30", icon: "bell-slash" },
};

/** Ajustes de los avisos en este teléfono, para el perfil. */
export function AvisosPanel(): JSX.Element {
  const { studio, mode } = usePortal();
  const { data: ng, source } = useNegocio();
  const { toast } = useToast();
  const [permission, setPermission] = useState<AvisosPermission | null>(null);
  const [prefs, setPrefs] = useState<AvisosPrefs>(DEFAULT_AVISOS);

  const [instant, setInstant] = useState(false);
  const [testing, setTesting] = useState(false);

  const look = useCallback(() => {
    void avisosPermission().then(setPermission).catch(() => {});
    void phoneIsLive().then(setInstant);
  }, []);
  useEffect(() => {
    look();
    void readAvisosPrefs().then(setPrefs);
    // Al volver de los ajustes del teléfono puede haber cambiado.
    const sub = AppState.addEventListener("change", (s) => s === "active" && look());
    return () => sub.remove();
  }, [look]);

  const change = (patch: Partial<AvisosPrefs>): void => {
    const next = { ...prefs, ...patch };
    setPrefs(next);
    void saveAvisosPrefs(next)
      .then(syncAvisosTask)
      .then(look)
      .then(() => scheduleMornings(source === "live" ? ng : null))
      .catch(() => toast.show({ label: "No se guardó el cambio", variant: "danger" }));
  };
  const allow = async (): Promise<void> => {
    const now = await askAvisos();
    setPermission(now);
    await syncAvisosTask();
    look();
    if (now === "on") {
      void hapticSuccess();
      toast.show({ label: "Avisos activados", variant: "success" });
    }
  };

  const test = async (): Promise<void> => {
    if (testing) return;
    setTesting(true);
    try {
      await testAviso(mode === "live");
    } catch (e) {
      toast.show({ label: e instanceof Error ? e.message : "No se pudo enviar la prueba", variant: "danger" });
    } finally {
      setTesting(false);
      look();
    }
  };

  const s = STATE[permission ?? "ask"];
  return (
    <View className="gap-3">
      <View className="flex-row items-center gap-3 rounded-2xl border border-border bg-surface-secondary p-3">
        <Bubble icon={s.icon} color={s.color} size={36} />
        <View className="min-w-0 flex-1">
          <Text className="text-[13px] font-semibold text-foreground">{s.title}</Text>
          <Text className="text-[11.5px] text-muted">{permission === "on" && instant ? "Llegan al momento, aunque la app esté cerrada." : s.text}</Text>
        </View>
        {permission === "on" ? (
          <PillButton label="Probar" size="sm" variant="secondary" onPress={() => void test()} />
        ) : permission ? (
          <PillButton label={permission === "ask" ? "Activar" : "Ajustes"} size="sm" onPress={() => void allow()} />
        ) : null}
      </View>

      {permission === "on" ? (
        <>
          <SwitchRow label="Avisar en este teléfono" description={studio ? "Entregas, firmas, cambios y mensajes de tus clientes" : "Peticiones, piezas por aprobar, mensajes y documentos"} value={prefs.on} onChange={(on) => change({ on })} />
          {prefs.on ? (
            <>
              <View className="gap-1.5">
                <Text className="px-1 text-[12.5px] font-semibold text-foreground">Recordatorio de reuniones</Text>
                <HorizontalScrollShadow surface="surface" size={18}>
                  <View className="flex-row gap-1.5">
                    {MEETINGS.map(([min, label]) => <TagPill key={min} label={label} active={prefs.meeting === min} onPress={() => change({ meeting: min })} />)}
                  </View>
                </HorizontalScrollShadow>
              </View>
              {studio ? (
                <>
                  <SwitchRow label="Resumen de la mañana" description="Cobros, tareas, seguimientos y publicaciones del día" value={prefs.morning} onChange={(morning) => change({ morning })} />
                  {prefs.morning ? (
                    <View className="flex-row gap-1.5">
                      {MORNINGS.map((at) => <TagPill key={at} label={at} active={prefs.morningAt === at} onPress={() => change({ morningAt: at })} />)}
                    </View>
                  ) : null}
                </>
              ) : null}
            </>
          ) : null}
        </>
      ) : null}
      {mode !== "live" ? <Text className="px-1 text-[11.5px] text-muted">En la demostración no llegan avisos de verdad; «Probar» sí funciona.</Text> : null}
    </View>
  );
}
