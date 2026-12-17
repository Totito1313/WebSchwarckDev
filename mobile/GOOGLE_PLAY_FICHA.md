# Ficha completa para Google Play Console — Schwarck · Mi proyecto

> **Importante antes de subir:** usa **SIEMPRE** el archivo `Schwarck-Portal-v1.2.1-play.aab` (compilado con `-PschwarckDist=play`). **No** subas el APK `direct` a Google Play: la edición `play` elimina el permiso `REQUEST_INSTALL_PACKAGES` y todo el código de descarga/instalación de APK para cumplir las políticas de Google Play (Abuso de dispositivos y redes).

---

## 1. Datos básicos del paquete

| Campo | Valor |
| --- | --- |
| **Application ID / Package name** | `com.schwarckdev.portal` |
| **Nombre de la app** (máx. 30 caracteres) | `Schwarck · Mi proyecto` *(22 caracteres)* |
| **Versión inicial** | `1.2.1` (`versionCode: 4`) |
| **Idioma predeterminado** | Español (España) `es-ES` o Español (Latinoamérica) `es-419` |
| **Tipo** | Aplicación |
| **Precio** | Gratis |
| **Categoría** | **Empresas** *(alternativa: Productividad)* |
| **Etiquetas sugeridas** (máx. 5) | `Empresas`, `Productividad`, `Gestión de proyectos`, `Marketing`, `Colaboración` |
| **Correo de contacto del desarrollador** | `soporte@schwarckdev.com` |
| **Sitio web** | `https://schwarckdev.com` |
| **Política de privacidad** *(desplegar web primero)* | `https://schwarckdev.com/portal/privacidad/` |
| **URL de eliminación de cuenta** | `https://schwarckdev.com/portal/privacidad/#eliminar-cuenta` |

---

## 2. Ficha principal de Play Store (copiar y pegar)

### Descripción breve *(máx. 80 caracteres — 77 usados)*
```text
Sigue tu proyecto, aprueba contenido y envía material a Schwarck Developer.
```

### Descripción completa *(máx. 4000 caracteres — ~1.650 usados)*
```text
Schwarck · Mi proyecto es el portal privado de clientes de Schwarck Developer. Reúne en un solo lugar el seguimiento de tus proyectos, tu calendario de contenido, tus entregas y los documentos de tu negocio, sin perder tiempo buscando archivos entre correos o chats.

QUÉ PUEDES HACER EN LA APP

• Resumen y cronología al día
Consulta de un vistazo los avances diarios, hitos completados, anuncios del estudio y próximas reuniones, con sincronización en tiempo real.

• Calendario de marketing y aprobaciones
Explora las piezas programadas con su vista previa y galería de imágenes. Aprueba publicaciones, solicita ajustes con notas claras o deja comentarios en cada pieza con un solo toque.

• Métricas y leads
Revisa el rendimiento de tus campañas y publicaciones, y lleva el control de los contactos recibidos.

• Peticiones y entregas rápidas
Responde a lo que el estudio necesita (textos, enlaces, fotos o archivos) directamente desde tu teléfono y revisa el historial de entregas completadas.

• Recursos y documentos
Accede a enlaces, archivos compartidos, propuestas, cotizaciones y facturas vinculadas a tu portal.

• Diseñada para tu tranquilidad
- Modo claro, oscuro AMOLED o automático según tu teléfono.
- Carga rápida con caché local y aviso de estado sin conexión.
- Bloqueo biométrico opcional (huella o reconocimiento facial) y sesión cifrada en el dispositivo.
- Configuración de categorías de avisos y horario de no molestar.
- Modo demo integrado para explorar la experiencia antes de iniciar sesión.

NOTA SOBRE EL ACCESO
Esta aplicación está dirigida a clientes de Schwarck Developer y al equipo del estudio. Las cuentas se entregan por invitación del estudio. Si quieres probar la interfaz antes de iniciar sesión, puedes usar el modo Demo desde la pantalla de acceso.
```

---

## 3. Notas de la versión *(para «Novedades de esta versión»)*
```text
Primera publicación de Schwarck · Mi proyecto en Google Play:
• Resumen de proyecto, cronología diaria y avisos del estudio.
• Calendario de marketing con vista previa de imágenes, galería completa y aprobación de piezas.
• Avisos al instante de lo nuevo en tu proyecto y recordatorio de tus reuniones.
• Propón publicaciones con tus propias fotos y comparte cada pieza como imagen.
• Gestión de peticiones, entregas, recursos y documentos.
• Modo claro, modo oscuro AMOLED, bloqueo biométrico y modo demo integrado.
```

---

## 4. Contenido de la aplicación (App Content)

### 4.1 Política de privacidad
- URL: `https://schwarckdev.com/portal/privacidad/`
- *(Asegúrate de haber desplegado `schwarckdev.com` antes de enviar a revisión para que devuelva HTTP 200).*

### 4.2 Anuncios
- **¿Tu app contiene anuncios?** → **No, mi app no contiene anuncios.**

### 4.3 Acceso a la app (App Access) — *CRÍTICO para evitar rechazo*
- **¿Algunas o todas las funciones están restringidas?** → **Sí, toda o parte de la funcionalidad requiere inicio de sesión.**
- **Instrucciones para el revisor de Google** *(recomendado crear además una cuenta de prueba en `Portal › Accesos`, p. ej. `reviewer@schwarckdev.com`, con un portal de muestra)*:
  - **Opción A (más rápida, ya integrada):**
    - Nombre: `Acceso Demo cliente`
    - Instrucciones: `No se requiere cuenta para revisar la interfaz: en la pantalla de inicio de sesión, toca "Cliente" (o "Estudio") en «O explora el portal sin cuenta». Si prefieres probar con sesión real en servidor, usa las credenciales de abajo.`
  - **Opción B (recomendada junto con A):** crea un usuario de prueba en `Portal de clientes › Accesos` con rol `Miembro` o `Solo lectura` en un portal de ejemplo y pega aquí su correo y contraseña (mantén esa cuenta activa durante toda la revisión).

### 4.4 Clasificación de contenido (IARC)
- Categoría del cuestionario: **Utilidad, productividad, comunicación u otros** (o **Todas las demás categorías**).
- Violencia, contenido sexual, lenguaje malsonante, sustancias, apuestas: **No** a todo.
- Interacción entre usuarios (comentarios/mensajes privados entre cliente y estudio): **Sí** (solo comunicación privada moderada dentro del portal del proyecto, no foro público).
- Comparte ubicación física: **No**.
- Compras digitales dentro de la app: **No** *(las facturas son de servicios externos contratados con el estudio, no contenido digital in-app)*.
- Resultado esperado: **PEGI 3 / Everyone (E) / Para todos**.

### 4.5 Audiencia objetivo y contenido
- Grupo de edad: **18 años o más** (herramienta empresarial/B2B).
- ¿Podría atraer involuntariamente a niños? → **No**.

### 4.6 Seguridad de datos (Data Safety)
- **¿Recopila o comparte alguno de los tipos de datos obligatorios?** → **Sí** *(solo recopilación; **no** se comparten con terceros)*.
- **¿Todos los datos se cifran en tránsito?** → **Sí** *(HTTPS/TLS)*.
- **¿Ofreces una forma de solicitar la eliminación de la cuenta y los datos?** → **Sí** → `https://schwarckdev.com/portal/privacidad/#eliminar-cuenta`.
- **¿Ofreces una forma de solicitar eliminar datos sin borrar la cuenta?** → **Sí** *(mismo enlace/correo `soporte@schwarckdev.com`)*.

| Tipo de dato | ¿Recopilado? | ¿Compartido? | ¿Opcional? | Finalidad |
| --- | --- | --- | --- | --- |
| **Información personal → Nombre** | Sí | No | No *(asignado en cuenta)* | Funcionalidad de la app, Administración de la cuenta |
| **Información personal → Correo electrónico** | Sí | No | No | Funcionalidad de la app, Administración de la cuenta |
| **Información personal → Dirección / Teléfono** | Sí *(solo si el cliente edita su ficha de negocio)* | No | Sí | Funcionalidad de la app |
| **Mensajes → Otros mensajes en la app** | Sí *(comentarios y notas de proyecto)* | No | Sí | Funcionalidad de la app |
| **Fotos y vídeos → Fotos / Vídeos** | Sí *(solo si el usuario los sube manualmente)* | No | Sí | Funcionalidad de la app |
| **Archivos y documentos** | Sí *(solo si el usuario los sube manualmente)* | No | Sí | Funcionalidad de la app |
| **Dispositivo u otros IDs** | Sí *(identificador de la instalación, para entregar los avisos con Firebase)* | No | Sí *(se apaga en Perfil)* | Funcionalidad de la app |
| **Ubicación / Financieros / Salud / Analítica** | **No** | No | — | — |

*(Nota: la biometría la procesa Android localmente y nunca sale del dispositivo; el bloqueo de pantalla biométrico NO se declara como recopilación de datos).*

### 4.7 Otras declaraciones
- **App de noticias:** No.
- **COVID-19:** Mi app no es de rastreo ni estado de COVID-19.
- **App gubernamental:** No.
- **Funciones financieras:** Mi app no ofrece funciones financieras *(solo muestra facturas/cotizaciones emitidas por el estudio)*.
- **Salud:** Mi app no tiene funciones de salud.
- **ID de publicidad (Advertising ID):** No *(la app no usa Google Play Services Ads ni SDKs de anuncios)*.

---

## 5. Gráficos y recursos necesarios en Play Console

| Recurso | Requisitos | Dónde lo tienes / qué falta |
| --- | --- | --- |
| **Icono de la app** | `512 × 512 px`, PNG 32-bit (máx. 1 MB) | **Listo:** `public/cliente/icon-512.png` *(ya es 512×512 PNG)* |
| **Gráfico de funciones (Feature graphic)** | `1024 × 500 px`, PNG/JPG (máx. 15 MB) | **Listo:** `public/img/studio/play/00-grafico-de-funciones.jpg`. Se cambia en el estudio de gráficos (`/apps/tienda/?app=studio`). |
| **Capturas de teléfono** | Mín. **2** (recomendado **4–6**), relación `9:16` (ej. `1080 × 1920 px`), PNG/JPG | **Listas:** 8 capturas en oscuro, con marco y titular, en `public/img/studio/play/` (`01` a `08`). Se cambian en el estudio de gráficos. |
| **Capturas de tablet (opcional)** | 7" y 10" | Opcional si solo apuntas a teléfonos. |

---

## 6. Sobre la prueba de los 12 testers

- Si tu cuenta de **Google Play Console es personal** y se creó **después del 13 de noviembre de 2023**, Google exige **12 testers suscritos (opt-in) durante 14 días consecutivos** en **Prueba cerrada (Closed testing)** antes de habilitar el paso a **Producción**.
- Si es una **cuenta de organización** (o personal creada antes del 13 nov 2023), **no** requiere los 12 testers.
- **Truco útil mientras tanto:** en **Prueba interna (Internal testing)** puedes subir el `.aab` y añadir hasta **100 correos de clientes** al instante (sin revisión larga ni requisito de 12 testers). Además, el **APK directo** con autoactualización te permite actualizar a tus clientes directamente desde tu web sin esperar a Google Play.

---

## 7. Cómo publicar futuras actualizaciones

### A) En el APK directo (sin Google Play)
1. Sube `version` y `android.versionCode` en `mobile/app.json`, `version` en `mobile/package.json` y `versionCode`/`versionName` en `mobile/android/app/build.gradle`.
2. Ejecuta en `mobile/`:
   ```powershell
   npm run build:apk
   ```
   Generará `Schwarck-Portal-vX.Y.Z-direct.apk` en tu Escritorio e imprimirá `sizeBytes` y `sha256`.
3. Sube ese `.apk` a tu alojamiento HTTPS directo (p. ej. **Cloudflare R2** — 10 GB gratis y sin límite de 25 MB — o un **release público de GitHub**).
   *(Nota: Cloudflare Workers Static Assets y KV tienen un límite de 25 MB por archivo, por eso el `.apk` de ~40–60 MB no cabe dentro de `dist/`).*
4. Entra en `https://schwarckdev.com/apps/#studio/apk` (**Apps › Schwarck Studio › Versiones y APK**), rellena versión, `versionCode`, URL HTTPS del `.apk`, `sha256`, `sizeBytes` y novedades, y pulsa **Publicar versión**.
5. En menos de 1 minuto, al abrir la app en cualquier teléfono, saldrá automáticamente el pop-up recomendando actualizar, descargará con barra de progreso, verificará la huella SHA-256 y lanzará el instalador de Android.

### B) En Google Play Store (AAB)
```powershell
cd mobile
npm run build:aab
```
Generará `Schwarck-Portal-vX.Y.Z-play.aab` en tu Escritorio (sin `REQUEST_INSTALL_PACKAGES` ni código de autoactualización).
