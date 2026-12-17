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
- **Modos demo integrados**: desde la pantalla de acceso puedes probar **Demo cliente** o **Demo estudio** sin cuenta. Las empresas y las publicaciones son inventadas; sus imágenes están en `public/img/demo/` de la web.

### Desde la 1.2.0

- **Avisos del teléfono** (`src/lib/avisos.ts`, `src/lib/push.ts`, `src/components/Avisos.tsx`). Llegan al instante por Firebase si la compilación lleva `google-services.json` (cómo se pone, en `docs/avisos-al-instante.md`). De respaldo, Android despierta la app cada 15 minutos o más (`expo-background-task`), la app mira Supabase y enseña lo nuevo. El resumen de la mañana y los recordatorios de reuniones se dejan programados en el propio teléfono. Se gestionan en **Perfil › Notificaciones**, con un botón **Probar**.
  - La tarea se define en `index.ts`, que es la entrada de la app. No la muevas a `_layout.tsx`: con la app cerrada esa pantalla no se carga y la tarea no existiría.
  - Para probarla a mano con la app cerrada: `adb shell cmd jobscheduler run -f -n androidx.work.systemjobscheduler com.schwarckdev.portal <id>` (el id sale en `adb shell dumpsys jobscheduler`). Tras un `am kill`, la primera vez solo recoloca la tarea y la segunda la ejecuta.
- **Calendario de la empresa** (`src/lib/agenda-negocio.ts`, `src/components/negocio/NegocioCalendario.tsx`): cobros, tareas, seguimientos, entregas, reuniones, publicaciones y campañas en día, semana o mes.
- **Compartir como imagen** (`src/lib/compartir*.ts`, `src/components/Compartir.tsx`): una publicación, un carrusel o los resultados del mes salen dibujados a 1080 px por la hoja de compartir del sistema. Enviar varias imágenes a la vez lo hace el módulo nativo `CompartirModule.kt`.
- **Imágenes al proponer o crear publicaciones** (`src/components/Adjuntos.tsx`): hasta 10, en orden. El cliente solo ve **Proponer** si su portal tiene ese permiso (perfil **Colaborar**, en Accesos).
- **Pegar de Nexus** está apagado; se enciende en **Perfil › Herramientas del estudio**.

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

## Compilar para distribución Android (APK directo vs Google Play AAB)

La app tiene dos variantes controladas por `-PschwarckDist` (ver `plugins/with-app-updater.js` y `scripts/build-android.ps1`):

- **`direct` (APK):** incluye `REQUEST_INSTALL_PACKAGES`, `UpdaterFileProvider` y el descargador nativo HTTPS con verificación SHA-256. Al abrir, consulta `https://schwarckdev.com/api/portal-app/version` y guía la descarga e instalación.
- **`play` (AAB):** elimina `REQUEST_INSTALL_PACKAGES` (`tools:node="remove"`) y compila un stub vacío sin bytecode de instalación de APK para cumplir las políticas de Google Play.

```powershell
cd mobile
npm run build:apk          # Genera Schwarck-Portal-vX.Y.Z-direct.apk en el Escritorio e imprime sha256 y sizeBytes
npm run build:aab          # Genera Schwarck-Portal-vX.Y.Z-play.aab para Google Play
npm run build:android-all  # Genera ambos
```

- `mobile/android/` no está en Git: lo nativo se cambia en `plugins/with-app-updater.js`, `plugins/android-updater/` y `app.json`, y también en `android/` si ya existe.
- Requiere `mobile/android/keystore.properties` y `mobile/android/app/schwarck-release.jks` (ambos fuera de Git).
- Antes de compilar una versión nueva, sube `version` y `android.versionCode` en `app.json`, `version` en `package.json` y `versionCode`/`versionName` en `android/app/build.gradle`.
- Para publicar una actualización directa: sube el `.apk` a un enlace HTTPS directo (Cloudflare R2 o un release público de GitHub; supera el tope de 25 MB de Cloudflare Workers) y regístralo en `https://schwarckdev.com/apps/` → **App Portal (APK)**.
- Para subir a Google Play Console, la ficha completa está en `mobile/GOOGLE_PLAY_FICHA.md` y la política de privacidad en `https://schwarckdev.com/portal/privacidad/`.

## Cómo sacar la app de iOS sin un Mac

La app es la misma para Android e iOS. Para iPhone se compila en los servidores de Expo (EAS Build), así que no hace falta un Mac. Lo que sí pide Apple es una cuenta de desarrollador.

**Lo que tiene que hacer el dueño una sola vez:**

1. Darse de alta en el **Apple Developer Program** (99 USD al año) con su Apple ID, en developer.apple.com. Sin esa cuenta, Apple no deja instalar la app en ningún iPhone.
2. Crear una cuenta gratis en **expo.dev**.
3. En una terminal, dentro de `mobile/`, entrar y enlazar el proyecto. Las contraseñas se escriben ahí, nunca en un archivo:
   ```bash
   npx eas-cli login
   npx eas-cli init
   ```
   `init` añade a `app.json` el número del proyecto en Expo. Hay que subirlo al repositorio.

**Cada vez que haya una versión nueva para iPhone:**

```bash
npx eas-cli build -p ios --profile testflight
npx eas-cli submit -p ios --profile testflight
```

La primera vez, `build` pide entrar con el Apple ID y crea solo los certificados. `submit` la sube a **TestFlight**. Desde App Store Connect › TestFlight se invita a cada persona por su correo. Ella instala la app **TestFlight** en su iPhone y desde ahí la nuestra. No sale en la App Store. Cada versión dura 90 días en TestFlight.

**Si se prefiere sin TestFlight** (perfil `interna`), hay que registrar antes cada iPhone con `npx eas-cli device:create`, que da un enlace para abrir en ese teléfono. Después, `npx eas-cli build -p ios --profile interna` da un enlace de instalación directa.

Los permisos que pide en el iPhone (cámara, fotos, micrófono para el sonido de los vídeos y Face ID) están escritos en `app.json`. EAS los pone solos al compilar, porque la carpeta `ios/` no se sube al repositorio.

## Verificación de código
```bash
npm run typecheck
npm run lint
```
