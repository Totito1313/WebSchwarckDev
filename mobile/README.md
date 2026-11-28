# Schwarck · App Móvil Nativa (`mobile/`)

Aplicación móvil nativa para Android e iOS construida con **Expo SDK 58**, **React Native**, **HeroUI Native (`heroui-native`)**, **Uniwind** y **Supabase** — compartiendo el mismo backend (`portal_*`) y el mismo lenguaje de diseño que `/admin/negocio/` y `/cliente-nuevo/`.

## Qué incluye esta versión
- **Sistema de diseño Schwarck en HeroUI Native + Uniwind** (`src/global.css`): tema claro (`#f1f2f3` / `#ffffff` / cian `#00b8d4`) y modo oscuro AMOLED (`#000000` / `#17171a` / cian `#00e5ff`) sincronizado con el sistema o seleccionable manualmente desde **Perfil**.
- **Seguridad nativa**:
  - Sesiones de Supabase guardadas en **Android Keystore / iOS Keychain** mediante `expo-secure-store` (con particionado seguro para JWT largos).
  - **Bloqueo biométrico** opcional con huella / Face ID (`expo-local-authentication`).
- **Estabilidad y velocidad offline**:
  - Caché local *stale-while-revalidate* (`AsyncStorage`) para arrancar con datos instantáneos y sincronizar en segundo plano.
  - Suscripción **Supabase Realtime** para reflejar cambios del estudio al instante.
- **Pantallas completas**:
  - `Inicio` (cliente y modo estudio con selector de portales en `BottomSheet`).
  - `Cronología` (trabajo diario, avisos y cierres filtrables).
  - `Marketing` (Calendario con `BottomSheet` nativo de aprobación + comentarios, Métricas y Leads).
  - `Recursos` (Facturas/documentos con apertura en navegador seguro + buscador `SearchField` + categorías `TagGroup`).
  - `Peticiones` (KPIs, filtros por estado y compositor nativo de entregas).
  - `Perfil` (proyecto y etapas, selector de portal, apariencia, bloqueo biométrico y cierre de sesión).
- **Modos demo integrados**: desde la pantalla de acceso puedes probar **Demo cliente** o **Demo estudio** sin cuenta.

## Cómo probar y compilar en Android

```bash
cd mobile
npm install
npm run start
```

- **En teléfono físico (más rápido)**: escanea el QR con **Expo Go** o usa un *Development Build*:
  ```bash
  npx expo run:android
  ```
- **En Android Studio / APK nativo**:
  ```bash
  npx expo prebuild --platform android
  ```
  Luego abre la carpeta generada `mobile/android` directamente en **Android Studio** (o compila un APK/AAB con EAS Build: `npx eas build -p android --profile preview`).

## Verificación de código
```bash
npm run typecheck
npm run lint
```
