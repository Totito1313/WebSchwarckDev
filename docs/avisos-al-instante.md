# Avisos al instante en la app de teléfono

Cuando pasa algo en un portal (un mensaje, una pieza por aprobar, una firma), el servidor se lo dice a Firebase, Firebase despierta la app aunque esté cerrada y la app enseña el aviso. Firebase es un servicio gratuito de Google; para esto no pide tarjeta.

Sin esta configuración todo funciona igual, pero los avisos tardan 15 minutos o más.

## Lo que haces tú, una sola vez (unos 5 minutos)

### 1. Crear el proyecto

1. Entra en <https://console.firebase.google.com> con tu cuenta de Google y pulsa **Crear un proyecto**.
2. Nombre: `Schwarck Studio`.
3. Cuando ofrezca **Google Analytics**, desactívalo. No hace falta, y así no hay que declararlo en Google Play.

### 2. Registrar la app

1. En la portada del proyecto, pulsa el icono de **Android**.
2. Nombre del paquete, exactamente: `com.schwarckdev.portal`. Lo demás se deja vacío.
3. Pulsa **Registrar app** y luego **Descargar google-services.json**. Déjalo en Descargas.
4. Los pasos siguientes que muestra la página (Gradle, SDK) **no** hacen falta: cierra con la ✕.

### 3. Darle permiso al servidor

1. En Firebase: rueda dentada › **Configuración del proyecto** › **Cuentas de servicio** › **Generar nueva clave privada**. Se descarga un archivo con `firebase-adminsdk` en el nombre.
2. **Ese archivo es una contraseña.** No lo mandes por chat ni lo guardes en el proyecto.
3. Copia su contenido entero. En PowerShell:

   ```powershell
   Get-Content "$env:USERPROFILE\Downloads\*firebase-adminsdk*.json" -Raw | Set-Clipboard
   ```

4. Entra en <https://supabase.com/dashboard/project/zblcnysojrogwbflived/functions/secrets> y añade un secreto:
   - Nombre: `FCM_SERVICE_ACCOUNT`
   - Valor: pega lo copiado
5. Guarda y borra el archivo de Descargas.

## Lo que se hace después

1. `google-services.json` va a `mobile/google-services.json`. Git lo ignora.
2. Se compila: `npm run build:android-all`. Debe decir «Firebase: configurado, los avisos llegan al instante».
3. En el teléfono, **Perfil › Notificaciones** debe decir «Llegan al momento, aunque la app esté cerrada». **Probar** manda un aviso que da la vuelta entera.

## Estado

- 17 de diciembre de 2026: tabla `portal_devices` creada y función `portal` desplegada (versión 8), proyecto de Firebase `schwarck-studio` creado y secreto puesto. Probado de verdad en el emulador: con la app cerrada, un aviso del servidor llegó por Firebase y se vio en pantalla. Falta probarlo en un teléfono con una cuenta real.
- Se puede saber si el servidor ya tiene el secreto: <https://zblcnysojrogwbflived.supabase.co/functions/v1/portal?action=vapid> debe decir `"phones":true`.

## Cómo está hecho

| Pieza | Dónde |
| --- | --- |
| Tabla de teléfonos y sus dos funciones | `supabase/migrations/20261217120000_portal_devices.sql` |
| Envío a Firebase (firma, reintento, limpieza) | `supabase/functions/portal/fcm.ts` |
| A quién se avisa y con qué texto | `supabase/functions/portal/index.ts` (`toClient`, `toStudio`) |
| Registro del teléfono | `mobile/src/lib/push.ts` |
| Leer el aviso y a dónde lleva | `mobile/src/lib/push-mensaje.ts` |
| Enseñarlo sin repetir | `mobile/src/lib/avisos.ts` (`showPush`) |
| Datos de Firebase a recursos de Android | `mobile/plugins/firebase-valores.js` |

- **El mensaje es silencioso.** Lo enseña la app, así respeta No molestar y los ajustes de ese teléfono, y sabe que no debe repetirlo en su revisión de cada 15 minutos.
- **Un teléfono es de quien tiene la sesión.** Al cerrarla, el registro se anula en Firebase. Si entra otra persona, pasa a ser suyo. El aviso lleva para quién es, y con otra sesión no se enseña.
- **Firebase ve el título y el principio del texto** de cada aviso, como en cualquier app que lo use. Está dicho en la política de privacidad.
- Los registros muertos (app desinstalada) se borran solos al primer envío.

Pruebas, sin red:

```powershell
node --experimental-transform-types --no-warnings supabase/functions/portal/prueba.mjs
```

```powershell
npm --prefix mobile run test:avisos
```

## Si no llegan

- **Dice «con unos minutos de margen».** Esa compilación no llevaba `google-services.json`, o falta el secreto en Supabase.
- **Llegan con la app abierta, pero no cerrada.** Algunos fabricantes (Xiaomi, Huawei, Oppo, Vivo) cierran las apps. En los ajustes de Android, en la batería de la app, elige **Sin restricciones** y permite el **inicio automático**.
- **Los registros de la función `portal`** en Supabase dicen qué respondió Google. `SENDER_ID_MISMATCH` es que la app y el secreto son de proyectos de Firebase distintos.
