# Continuación del proyecto Schwarck

Este es el documento principal. Es para quien siga el desarrollo, sea una persona u otra IA. Dice qué hay, cómo tiene que verse, cómo se trabaja y qué falta, por orden.

**Si vas a tocar una pantalla, empieza por «Reglas de diseño de la interfaz».**

Escrito el 12 de diciembre de 2026 sobre `main`, commit `b0ad0d0`. Última actualización: **17 de diciembre de 2026** sobre `main` (`536109e`, `063aeaa`: pulido de documentos de punta a punta — `public-doc` v4 desplegada, `crm_docs` alineado, visor `/documento/` con carga diferida de fuentes, hidratación de `crm_doc_events` y motor PDF multipágina).

## Prompt para empezar una sesión nueva

Pega esto como primer mensaje, con la carpeta del repositorio abierta:

```text
Vas a continuar el proyecto Schwarck. Háblame siempre en español claro, sin jerga.

Antes de tocar nada, lee docs/continuacion-del-proyecto.md entero. Lo más importante es el
apartado «Reglas de diseño de la interfaz»: síguelo en cada pantalla, sin excepción.
Después lee, de PLAN_IMPLANTACION.md, la sección 2 y las primeras filas de la 6, y mira
git status y git log --oneline -10.

Reglas que no se rompen:
- Nada de zonas negras vacías: las tarjetas de una fila miden lo mismo y llenan el ancho.
- Usa las piezas del kit. Si falta algo, amplía el kit; no lo dibujes a mano en la pantalla.
- Mira cada pantalla en capturas, ancha y estrecha, antes de decir que está hecha.
- Hazlo todo tú: no lances subagentes ni flujos con varios agentes.
- Pide mi permiso cada vez antes de publicar funciones, aplicar migraciones o borrar datos.
- Añade a git solo rutas concretas. Nunca git add -A, git stash ni git reset --hard.
- No escribas contraseñas, llaves ni datos de clientes: el repositorio es público.
- Sin emojis en el código ni en la interfaz. No actives datos de demostración.

Cuéntame en pocas líneas qué has entendido, las reglas de diseño que vas a seguir y por cuál de
las tareas pendientes empezarías.
```

## Qué es

Un sistema para llevar el estudio: clientes, documentos, proyectos, tareas, horas, dinero, marketing y el portal de los clientes. Son dos aplicaciones y una base que las une:

| Pieza | Carpeta | Estado |
|---|---|---|
| Aplicación de Windows, en Rust con GPUI | `desktop/` | Activa. Es donde se trabaja ahora |
| Aplicación de teléfono, en React Native con Expo | `mobile/` | Activa (`v1.2.1`, `versionCode 4`). Dos salidas Android: `direct` (APK con autoactualización) y `play` (AAB limpio para Google Play) |
| Base de datos, entradas, archivos y funciones | `supabase/` | Activa. Proyecto `zblcnysojrogwbflived` |
| La web: portada, páginas de las apps, documentos públicos y el panel | `src/`, `index.html`, `portal/`, `apps/`, `admin/`, `worker/` | Panel nuevo en `/admin/` (Inicio, Apps, Negocio y Sitio web; una sola aplicación en `src/ui/panel/`) y estudio de gráficos en `/apps/tienda/` (`src/ui/graficos/`); ver README. El negocio web y el portal antiguo se borraron; `/cliente-nuevo/` está en pausa y solo lleva a la app. Activos: `/`, `/portal/` (alias `/studio/`), `/portal/privacidad/`, `/documento/#token` y `/api/portal-app/version` |
| Lo que comparten las aplicaciones | `shared/` | `sync-contract.json` y los casos de prueba de las cuentas |

**La decisión de fondo:** la web dejó de ser el panel. Supabase es el puente y las dos aplicaciones son las que se usan. Cada una guarda primero en su propio equipo y después sincroniza.

**Cuidado con `main`:** cada subida a `main` publica la web sola en Cloudflare. Si tocas algo de `src/`, comprueba antes que compila.

## Reglas de diseño de la interfaz

**Esto va primero.** Es lo que más le importa al dueño y por lo que ha devuelto más trabajo. Vale para el escritorio y, adaptado a la mano, para el teléfono. Salen de sus propias revisiones, no son gustos generales.

La idea de fondo: la aplicación tiene que parecer hecha de una sola vez. Dos pantallas que hacen lo mismo se ven y se comportan igual.

### Las tres que no se negocian

1. **Nada de zonas negras vacías.** Las detesta, en cualquier pantalla. Una tarjeta no se queda corta al lado de otra más alta, una rejilla no deja un hueco al final y una lista no termina a media ventana. Si sobra sitio, la pieza crece o enseña algo más útil. No se rellena con adornos.
2. **Cada pieza se hace una vez y se llama.** Antes de dibujar un botón, una lista o un selector, busca el que ya existe en el kit y úsalo. Si le falta algo, se amplía el del kit. Volver a dibujarlo a mano es el error que más se ha repetido.
3. **Se parte de HeroUI.** El aspecto y el comportamiento son los de HeroUI v3. La referencia está en el repositorio: `src/ui/theme.css` y los estilos de `node_modules/@heroui/styles/dist/components/`. No se adivinan medidas, radios ni colores.

### Disposición

- **Las tarjetas de una misma fila miden lo mismo,** de ancho y de alto. Para una rejilla, `card_grid`; si son pocas y dicen mucho, `fill_grid`, que llena siempre el ancho.
- **Una sola fila de mandos.** Las pestañas a la izquierda. A la derecha, en esa misma fila: filtros, orden, periodo, buscador y botones. Es la pieza `Toolbar`. Solo baja a dos filas si la ventana es estrecha.
- **Un segundo selector no abre otra línea.** Va a la derecha de las pestañas de la pantalla, a su misma altura.
- **Los contadores van en el subtítulo** o dentro de la pestaña, no en una línea aparte.
- **Todas las pantallas empiezan igual:** `PageHeader`, con su antetítulo, título, descripción y acciones a la derecha. Las fichas llevan además el enlace para volver.
- **Ningún botón repetido** en la misma pantalla.
- **Prueba siempre dos anchos:** 1700 y 1000. La ventana no baja de 900.

### Pestañas, selectores y botones

- **Todas las pestañas son la píldora con el indicador que se desliza,** con su bandeja detrás. Nunca subrayadas ni sueltas. Pieza: `count_tabs`.
- **Un estado se elige en un menú,** con su color. Nunca con un botón que va dando vueltas. Pieza: `status_menu`.
- **Varias acciones sobre lo mismo van en un botón con flecha** (`split_menu`) o en el menú «⋮» (`more_menu`), no en una fila de botones grises.
- **«Copiar» es un botón con menú.** Cada opción dice qué copia y de qué periodo, y al terminar sale un aviso. Pieza: `copy_menu_button`.
- **Los botones unidos conservan sus esquinas** al pasar el ratón.
- **Un solo botón principal (cian) por zona.** El resto, secundarios.
- **Los contadores con − y + son todos iguales** y nunca se estiran a lo ancho. Pieza: `Stepper`.
- **Sin atajos de teclado.** Ninguno. Chocan con la arroba de su teclado. Solo quedan Tab para pasar de campo y Esc para cerrar.

### Widgets y tableros

Inicio es la referencia. Marketing y el Portal usan el mismo motor: no se hace otro.

- **Cinco anchos,** en una rejilla de 12 columnas: XS (3), S (4), M (6), L (8) y XL (12). Y de una a tres filas de alto. Todo widget admite los cinco.
- **Más grande, más información. Más pequeño, más resumida,** pero sin perder lo importante. Cada uno dibuja tres densidades: `Compact`, `Regular` y `Expanded`.
- **Todo widget llena el alto de su vecino.** Se usa `FillRows` para que entren más filas si hay sitio.
- **Al personalizar:** fondo de puntos, vista previa de dónde va a caer, tirador para cambiar el tamaño y la misma ficha para quitarlo en todas partes.

### Listas, tablas y desplazamiento

- **Una lista es siempre la misma tabla** (`ListView`) y una fila suelta es siempre `ListRow`. Las de Facturas son el modelo.
- **Los tres tableros de columnas** (tareas, leads y publicaciones) son la misma pieza: `Kanban`.
- **Si algo se corta al lado, lleva su sombra** para que se note que sigue. Lo pone `ScrollArea`.
- **La rueda mueve una sola cosa.** Sobre una lista que se desliza, la lista. Fuera de ella, la página. Nunca las dos a la vez, y nunca se queda atascada encima de un widget.
- **Una lista que puede crecer sin fin se desliza dentro de su tarjeta;** no empuja el resto de la pantalla.

### Color, forma y adornos

- **El color dice algo.** Verde, bien o hecho. Ámbar, pendiente o conviene mirarlo. Rojo, vencido o se borra. Cian, la acción o lo activo. Gris, sin estado.
- **Nada de rayas ni rectángulos decorativos** en el borde de una tarjeta para dar color. Los ha mandado quitar dos veces.
- **Las imágenes y las barras respetan las esquinas redondeadas.** Es un fallo que se ha repetido con logos, portadas y barras de progreso.
- **Solo colores de la paleta.** El tema oscuro es negro puro, para pantallas AMOLED.
- **Iconos, no emojis.** Las marcas, las campañas y los espacios llevan su propio icono, para reconocerlos de un vistazo.

| | Claro | Oscuro |
|---|---|---|
| Fondo | `#f1f2f3` | `#000000` |
| Tarjeta | `#ffffff` | `#17171a` |
| Acento | `#00b8d4` | `#00e5ff` |
| Texto secundario | `#6e6e73` | `#9a9a9e` |

### Medidas

Se escriben con su nombre, nunca con el número suelto.

| Qué | Valores |
|---|---|
| Separación (`Space`) | `Xs` 4, `S` 8, `M` 12, `L` 16, `Xl` 24, `Xxl` 32 |
| Esquinas (`Radius`) | `Control` 12, `Card` 16, `Panel` 24, `Pill` redonda |
| Alto de los mandos (`ControlSize`) | `Sm` 32, `Md` 36, `Lg` 44 |
| Texto (`TextStyle`) | `Caption` 12, `Body` 14, `Title` 18, `Display` 30 |

La letra es Inter. Las cifras grandes van en Anton.

### Movimiento y avisos

- **El movimiento es corto y siempre con la misma curva,** la de HeroUI: `cubic-bezier(0.32, 0.72, 0, 1)`. Sirve para entender qué cambió, no para adornar.
- **Los avisos salen abajo a la derecha,** con la barra de tiempo dentro de la tarjeta. Pieza: `push_toast`.
- **Se avisa de lo que no se ve** (algo copiado, algo que falló), no de lo que ya se nota en pantalla.
- **Borrar pide confirmación** y dice qué se pierde y qué se queda.

### Textos

- Español claro y corto, como se lo dirías a alguien que no es técnico.
- Los botones dicen lo que hacen: «Crear campaña», no «Aceptar».
- Una pantalla vacía explica para qué sirve y trae el botón para empezar.
- Un error dice qué pasó y qué hacer, junto al campo que falla.
- **Nunca se nombra a Claude ni a ninguna IA como autor** de nada: lo que llega por el conector está «subido» o «agregado por MCP». Los botones y los avisos dicen «MCP» o «conector MCP». En los datos sigue `origin: "claude"`, porque de eso depende, por ejemplo, que el cliente no vea esas ideas en su portal.

### Enseñar la información que hace falta

Una ficha responde a lo que el dueño se pregunta, no solo a lo que hay guardado. Con Campañas pidió «qué anuncios tiene dentro, qué anuncios no tiene, qué link va a la campaña, qué objetivo tiene, tipo progresión, inicio, fin». Antes de diseñar una ficha, escribe esas preguntas y comprueba que cada una tiene respuesta a la vista. Lo que falta se dice, con el botón que lo arregla.

### Antes de dar una pantalla por hecha

1. ¿Queda alguna zona negra vacía, con pocos datos y con muchos?
2. ¿Las tarjetas de cada fila miden lo mismo?
3. ¿Hay algo dibujado a mano que ya exista en el kit?
4. ¿Los filtros y el buscador están en la fila de las pestañas?
5. ¿Los estados se eligen en un menú?
6. ¿La rueda mueve una sola cosa? ¿Lo que se corta lleva sombra?
7. ¿Las esquinas se ven bien con una imagen puesta y al pasar el ratón?
8. ¿Se ve bien a 1700 y a 1000, en claro y en oscuro?
9. ¿Se parece a la pantalla equivalente que ya estaba bien?

### En el teléfono

Las mismas reglas, con HeroUI Native. Los menús se abren como hoja desde abajo y los botones miden 44 como poco, para el dedo. El tema está en `mobile/src/global.css` y las piezas propias en `mobile/src/components/negocio/NegocioKit.tsx`.

## Reglas de trabajo

1. **Todo en la misma sesión.** Sin subagentes ni flujos de varios agentes.
2. **Español claro.** Sin jerga y sin dar nada por hecho.
3. **Permiso expreso cada vez** para publicar funciones de Supabase, aplicar migraciones o borrar datos. Un «sí» vale para esa vez, no para la siguiente.
4. **Git con cuidado.** Se añaden rutas concretas. Nunca `git add -A`, `git add .`, `git stash`, `git checkout --` ni `git reset --hard`. Nunca se sube `desktop/target/`.
5. **`docs/continuar-con-neon.md` no se toca** ni se sube: es del dueño.
6. **`mobile/`** volvió a tocarse el 16 de diciembre (miniaturas/galería en `MarketingScreen` y `PortalOverlays`, módulo nativo `AppUpdater` con separación `direct`/`play` y `v1.1.0`). Antes de tocar su código nativo, confirma con el dueño y recuerda actualizar también `mobile/plugins/android-updater/` porque `mobile/android/` está en `.gitignore`.
7. **Nada de datos de demostración** en la aplicación de verdad. Los de las capturas viven solo en las pruebas.
8. **Cero emojis** en el código y en la interfaz: solo iconos del kit.
9. **El repositorio es público.** Ni contraseñas, ni llaves, ni correos, ni datos de clientes.
10. **No se cierra su programa** ni se maneja su pantalla. Él hace la revisión a mano.

## Cómo se trabaja

### El escritorio

Desde `desktop/`, en una terminal con Rust en el `PATH`:

```bash
cargo check --workspace --all-targets --offline
cargo test --workspace --offline
```

Hoy pasan **298 pruebas** (`schwarck-core` 158, `schwarck-desktop` 94, `ui_metrics_guard` 4, `schwarck-pdf` 6, `schwarck-ui` 36). Para compilar el `.exe` y dejarlo en el Escritorio de Windows (unos 7–9 minutos):

```powershell
& ".\desktop\scripts\package-windows.ps1"
```

Si el programa está abierto, Windows no deja sustituirlo y la copia falla: el dueño tiene que cerrarlo. Después, compara la huella de los dos archivos con `Get-FileHash`.

**El icono del `.exe`** es el del estudio, el mismo de la app del teléfono. Está en `crates/schwarck-desktop/resources/schwarck.ico` y `build.rs` lo mete al compilar, junto con el nombre «Schwarck» que sale en el Administrador de tareas. GPUI usa ese mismo icono para la ventana y la barra de tareas. Si cambia el icono del estudio, se vuelve a hacer con `desktop\scripts\make-icon.ps1`.

**Ver las pantallas sin abrir la ventana.** Dibuja capturas con datos de mentira:

```bash
SCHWARCK_SHOTS="ruta/para/las/capturas" SCHWARCK_SHOTS_W=1700 SCHWARCK_SHOTS_ONLY="campana,sec-" \
  cargo test --offline -p schwarck-desktop --bin schwarck-desktop shots -- --ignored --nocapture
```

`SCHWARCK_SHOTS_ONLY` filtra por el principio del nombre. Con `SCHWARCK_SHOTS_H=850` la ventana mide ese alto, para ver una ventana emergente como en una pantalla de verdad. Mira siempre también un ancho estrecho (1000). Los nombres están en `shots.rs`.

### El teléfono (APK directo vs AAB Google Play)

Desde `mobile/`:

```powershell
npm run typecheck
npm run test:sync
npm run test:ajustes
npm run test:calendario
npm run test:avisos
npm run build:apk          # Schwarck-Portal-vX.Y.Z-direct.apk (con autoactualización, en el Escritorio)
npm run build:aab          # Schwarck-Portal-vX.Y.Z-play.aab (para Google Play, sin REQUEST_INSTALL_PACKAGES)
npm run build:android-all  # Ambos
```

- **Nunca subas el APK `direct` a Google Play:** solo la variante `play` (`-PschwarckDist=play`) omite `REQUEST_INSTALL_PACKAGES` y el bytecode de descarga/instalación de APK.
- Al subir versión, actualiza `version` y `android.versionCode` en `mobile/app.json`, `version` en `mobile/package.json` y `versionCode`/`versionName` en `mobile/android/app/build.gradle`.
- Como Cloudflare Workers tiene un tope de 25 MB por archivo y el APK pesa ~58 MB, el `.apk` se sube a un enlace HTTPS directo (Cloudflare R2 o un release público de GitHub) y su versión/URL/SHA-256 se publican desde `https://schwarckdev.com/apps/#studio/apk` (**Apps › Schwarck Studio › Versiones y APK**).

### Las funciones y la web

```bash
node --experimental-strip-types supabase/functions/negocio-mcp/prueba.mjs
node --experimental-strip-types supabase/functions/negocio-api/prueba.mjs
npm run test:fixtures
npx vite build
```

**Publicar el conector.** Siempre con el permiso del dueño. Son diez archivos, así que Supabase los toma de GitHub en el commit exacto que ya está subido. Se publica un solo `index.ts`, con `verify_jwt` en `false`:

```ts
import 'https://raw.githubusercontent.com/Totito1313/WebSchwarckDev/<commit completo>/supabase/functions/negocio-mcp/index.ts';
```

1. Haz el commit y súbelo. Comprueba por SHA-256 que los diez archivos de esa dirección son los locales.
2. Publica y mira en los registros (`function_edge_logs`) que contesta la versión nueva. Con una dirección falsa tiene que dar 404.
3. Para volver atrás, publica lo mismo con el commit anterior. La versión 7 es `f43c402`, la 8 `6d170fa` y la 9 `1e73059` (en la dirección va el commit completo).

El código queda dentro de lo publicado: si GitHub no responde, el conector sigue funcionando.

### Al terminar algo

1. Las pruebas en verde. No encadenes el commit a las pruebas sin mirar el resultado.
2. Una fila nueva arriba en `PLAN_IMPLANTACION.md`, sección 6.
3. Commit en español, con rutas concretas.
4. Subida a las dos ramas: `git push origin main` y `git push origin HEAD:ccr-8cfae255-xlghyr`.

## Dónde está cada cosa en el escritorio

| Carpeta | Qué hay |
|---|---|
| `desktop/crates/schwarck-core` | Los datos, las cuentas y las reglas. Sin interfaz. Lo nuevo empieza aquí, con sus pruebas |
| `desktop/crates/schwarck-ui` | El kit: medidas, botones, tarjetas, tablas, menús, tableros |
| `desktop/crates/schwarck-pdf` | Los PDF |
| `desktop/crates/schwarck-desktop` | Las pantallas. Solo pintan y llaman al núcleo |

### La página de inicio

Es la referencia de cómo tienen que ser los demás tableros. Sus archivos:

| Archivo | Qué hay |
|---|---|
| `schwarck-desktop/src/views.rs` | La pantalla (`render_home`), el catálogo de sus 25 widgets (`HOME_WIDGETS_CATALOG`, incluido `pinned_pages`), la disposición de fábrica (`HOME_BOARD`) y el dibujo de cada widget (`render_home_widget_slot`) |
| `schwarck-desktop/src/board.rs` | El motor de los tableros: arrastrar, cambiar de tamaño, quitar, añadir y restablecer. Lo comparten Inicio, Marketing y el Portal |
| `schwarck-desktop/src/widget_grid.rs` | Los mandos que salen al personalizar |
| `schwarck-ui/src/widgets/` | Los tamaños, las densidades, las filas que llenan el alto y la colocación |
| `schwarck-core/src/inicio.rs` | «Lo último que pasó» |
| `schwarck-core/src/dinero.rs` | Las cifras: cobrado, gastado, beneficio y por cobrar |
| `schwarck-core/src/models.rs` | Cómo se guardan la disposición, los accesos y las notas (`save_home_layout`, `save_home_shortcuts`, `save_home_notes`) |
| `mobile/src/components/negocio/NegocioHomeWidget.tsx` | El resumen en el teléfono |

Para añadir un widget a Inicio: una línea en `HOME_WIDGETS_CATALOG`, su dibujo en `render_home_widget_slot` con las tres densidades, y las cuentas en `schwarck-core`. Las pruebas comprueban que admite los cinco tamaños.

### El resto de las pantallas

| Zona | Pantalla | Archivo en `schwarck-desktop/src` | Cuentas en `schwarck-core/src` |
|---|---|---|---|
| Ventas | Leads | `views.rs`, `lead_dialogs.rs` | `models.rs` |
| Ventas | Clientes | `customers.rs` | `models.rs` |
| Ventas | Propuestas, cotizaciones y facturas | `documents.rs`, `doc_editor.rs`, `doc_sheet.rs`, `doc_panels.rs` | `editor.rs`, `finance.rs` |
| Ventas | Catálogo | `servicios_view.rs` | `catalog.rs` |
| Trabajo | Proyectos | `projects.rs` | `work.rs` |
| Trabajo | Tareas | `tasks.rs`, `task_page.rs`, `task_modal.rs` | `work.rs` |
| Trabajo | Horas | `hours.rs` | `work.rs` |
| Trabajo | Páginas | `pages_view.rs`, `richtext.rs` | `pages.rs` |
| Dinero | Cobros y gastos | `dinero_view.rs` | `dinero.rs` |
| Crecer | Marketing | `marketing_view.rs`, `marketing_hub.rs`, `marketing_pages.rs` | `marketing.rs` |
| Crecer | Campañas | `marketing_campaigns.rs` | `campaigns.rs` |
| Crecer | Portal de clientes | `portal_view.rs` (Resumen, Conversaciones, Portales, Accesos, Identidad) y `portal_cliente.rs` (Marketing, Peticiones, Cronología, Reuniones, Recursos y «Hoy en todos») | `portal.rs`, `portal_io.rs`, `portal_data.rs`, `portal_data_io.rs` |
| Negocio | Mi negocio | `negocio_view.rs` | `negocio.rs` |
| Negocio | Conexiones | `conexiones_view.rs`, `sync_auto.rs` | `health.rs`, `api_keys.rs`, `autosync.rs` |
| Negocio | Espacios | `spaces_view.rs` | `spaces.rs` |
| Negocio | Formas de cobro | `formas_view.rs` | `models.rs` |
| Negocio | Biblioteca | `biblioteca_view.rs` | `negocio.rs` |
| Negocio | Archivos | `archivos_view.rs`, `files.rs` | `storage.rs` |
| Negocio | Copia de seguridad | `copia_view.rs` | `backup.rs` |

La barra de arriba, las ventanas y los menús están en `main.rs`.

### Lo que comparten todas

- **Piezas compartidas que conectan el kit con la aplicación:** `shared.rs`. Mira aquí antes de dibujar nada: `count_tabs`, `card_grid`, `fill_grid`, `split_menu`, `more_menu`, `pick_menu`, `status_menu`, `search_in`.
- **Formularios:** `forms.rs` dice los campos, y `submit_modal` en `main.rs` los guarda.
- **Sincronización:** `sync.rs`, `autosync.rs` y `db.rs` en el núcleo; `sync_auto.rs` en las pantallas.

### Cómo añadir algo

- **Un campo nuevo en un dato:** en `models.rs`, con `#[serde(default, skip_serializing_if = …)]` para que lo vacío no viaje. Añádelo a `shared/sync-contract.json`.
- **Una pantalla o un panel:** las cuentas en `schwarck-core` con su prueba, y la pantalla con las piezas del kit.
- **Un formulario:** un `ModalKind` en `main.rs`, sus campos en `forms.rs` y su línea en `submit_modal`.
- **Una confirmación de borrar:** `request_delete` con un nombre de tabla propio, recogido en `confirm_delete_now`.

### El guardián

`desktop/crates/schwarck-desktop/tests/ui_metrics_guard.rs` cuenta las piezas dibujadas a mano y falla si suben. Los topes de hoy: `div()` 2684 (medido 2657), `px()` 2022 (medido 2007), colores sueltos 0 y alturas fijas 75 (medido 73). Si falla, usa una pieza del kit (como `pages_ui.rs` o `work_ui.rs`) en vez de subir el tope. Al cerrar un trabajo, baja los topes a lo medido.

### Trampas de GPUI ya pagadas

- **Nunca uses `.hidden().group_hover(..., |s| s.flex())`:** cambiar `display: none` a `flex` en hover salta `prepaint` de los hijos y cierra la app con `0xc0000409` (`gpui-pre-0.3.15/src/element.rs:571: must call prepaint before paint`). Mantén siempre `.flex()` y anima `opacity(0.0 -> 1.0)` (como `table_col_head_row`). Los pánicos se guardan en `%LOCALAPPDATA%\Schwarck\crash.log`.

- Las esquinas redondeadas no recortan a los hijos: las imágenes y los fondos necesitan las suyas.
- Dos `.hover()` en el mismo elemento cierran el programa en las pruebas.
- Dentro de una fila flexible, un ancho propio pide `.w()` y `flex_shrink_0`.
- La rueda del ratón llega a todo lo que se desliza: cuidado con una caja deslizante dentro de otra.
- En las pruebas, un clic fuera de la ventana no llega. Agranda la ventana con `simulate_resize`.
- La prueba `every_screen_draws` abre todas las pantallas: añade ahí las nuevas.

## La sincronización

Es lo más delicado. Un cambio se guarda en el equipo y entra en una cola, en la misma operación.

1. **Baja** lo nuevo del servidor, sin pisar lo que está en la cola.
2. **Sube** la cola en lotes de 100. Si el servidor rechaza un lote, sube los cambios de uno en uno.
3. **Vuelve a bajar,** para quedarse con lo que el servidor añadió, como los números de factura.

Reglas que hay que mantener:

- Un cambio solo sale de la cola si nadie lo volvió a tocar mientras subía.
- Los ajustes del negocio van todos en una fila y se juntan clave a clave, comparando con los últimos que bajaron.
- En lo demás, si se cambia lo mismo en dos equipos, gana lo último que se sube.
- La sesión se renueva de una en una. La llave de renovar vale una sola vez.
- Va sola al abrir, 4 segundos después del último cambio, al volver a la ventana y cada 3 minutos. La primera vez en cada equipo la pide el usuario.
- En un filtro sencillo de Supabase (`id=eq.…`) el valor va **sin comillas**. Solo se ponen dentro de `in.(…)` y `or=(…)`. Con comillas no encuentra nada y tampoco da error.

Las pruebas `round_trip_tests` de `sync.rs` montan un servidor de mentira que cambia filas en plena subida. Si tocas la sincronización, empieza por ahí.

## Supabase

| Función | Para qué | Versión |
|---|---|---|
| `negocio-mcp` | El conector MCP, con 92 herramientas para toda la app, cada parte en su archivo; cada conexión con sus permisos | 12 (`111a38a`) |
| `negocio-api` | La API con llaves para otras aplicaciones | 2 |
| `portal` | Cuentas, enlaces mágicos (`token_hash`) y avisos del portal de clientes, también a los teléfonos (`fcm.ts`) | 8. Lo desplegado es un `index.ts` de una línea que trae el código del repositorio en un commit fijo (`6472184`) |
| `portal-mcp` | El conector para IA de cada portal | 4 |
| `public-doc` | La página pública de cada documento | 3 |

- Las cinco van con `verify_jwt` apagado: cada una comprueba su propia llave.
- Las tablas del estudio empiezan por `crm_` y las del portal por `portal_`. Todas tienen reglas de acceso por fila.
- Lo que no debe verse desde fuera está en el esquema `private`.
- Los archivos van a los almacenes `negocio`, `negocio-exports`, `negocio-backups` y `portal`.
- Antes de aplicar una migración, compara `supabase/migrations/` con la lista de las aplicadas en el proyecto. Hazlo por el nombre: las fechas del archivo y las del servidor no coinciden.

Cómo usar el conector y la API está en `docs/guia-ia-negocio.md`.

## Lo que está hecho

- Las 8 fases del plan de componentes (`desktop/PLAN_UX_COMPONENTES.md`).
- El catálogo, con fotos, categorías y su paso a las facturas y al PDF.
- Campañas y su ficha, con enlace, objetivo, progreso y anuncios.
- El conector para IA y la API, publicados. Las llaves se crean desde Conexiones.
- La sincronización automática del escritorio.
- El conector para IA crea y cambia campañas (13 de diciembre, versión 4).
- Conexiones con permisos y Marketing completo por MCP (14 de diciembre): cada IA o app con su llave `nk_…` y lo que puede tocar, creada en Mi negocio › Conexiones del escritorio o del teléfono. El conector sube logos, imágenes y vídeos a las marcas y al calendario, aprueba, programa y publica cuando el dueño lo pide, apunta resultados y borra solo con su permiso y su confirmación. El teléfono ya enseña el logo de las marcas, la portada en el calendario y las imágenes y vídeos de cada publicación y marca.
- **Entrega del 16 de diciembre (`eb193e0`..`e8344a2`):** campañas Meta Ads con importación CSV, calendario Marca-Portal unificado (`20261216120000_unify_brand_portal_calendar.sql`), modal de Cliente en 2 columnas, pop-up del temporizador en la barra superior centrado dinámicamente, paneles animados del editor de documentos, corrección del crash de Páginas (`0xc0000409`), transferencia automática y manual de calendario/imágenes Marca → Portal, miniaturas y galería de imágenes en la APK, áreas de texto redimensionables, acordeón continuo en Portal › Accesos y enlaces mágicos con `token_hash` (`portal` v7 + `verifyOtp`), 8 bloques ricos en Páginas y widget `Páginas fijadas` en Inicio, rediseño de Tareas (vista Resumen, asistente flotante de 5 pasos, modal de detalle, recurrencia, resúmenes del día y avisos manuales/opcionales al portal), enlace Dinero-Ventas + gastos recurrentes explícitos + modal **Estado de negocio** con PDF, y sistema de autoactualización APK (`v1.1.0`, variante `direct` vs `play` AAB para Google Play, panel `/apps/` → **App Portal (APK)**, `/portal/privacidad/` y `mobile/GOOGLE_PLAY_FICHA.md`).
- **App de teléfono 1.2.0 (17 de diciembre):** avisos del teléfono sin Firebase (revisión cada 15 minutos o más, resumen de la mañana y recordatorio de reuniones), calendario de la empresa, compartir publicaciones, carruseles y resultados como imagen, imágenes al proponer publicaciones, miniaturas en el mes de Marketing, accesos a Conexiones y servidor desde el perfil, Nexus apagado de fábrica y demo con empresas inventadas. Cómo está hecho cada punto, en `mobile/README.md`.

El detalle de cada entrega, con sus archivos y su commit, está en `PLAN_IMPLANTACION.md`, sección 6.

## Lo que falta, por orden

### 1. Comprobar con la cuenta real

Solo lo puede hacer el dueño. Nada de esto se ha visto funcionar fuera de las pruebas:

- La primera sincronización. «Cambios por subir», en Conexiones, debe quedar en 0.
- El conector: crear una publicación, cambiarla y quitarla.
- La API: crear una llave y hacer la primera petición.
- Que los cambios hechos en el ordenador lleguen al teléfono, y al revés.
- El panel nuevo con la contraseña de verdad: marcar un paso en **Apps › Schwarck Studio › Google Play**, recargar y ver que sigue. En Supabase Auth → URL Configuration, fijar `Site URL = https://schwarckdev.com`.
- Dar un acceso de prueba desde **Portal › Accesos** y entrar con él en la app. El mensaje manda a `https://schwarckdev.com/portal/`. Ya no hay enlace de acceso sin contraseña: lo abría el portal web y la app no sabe hacerlo.
- En portales ya existentes previos al 16 dic: pulsar **Transferir calendario** una vez para copiar sus publicaciones e imágenes del bucket `negocio` al bucket `portal`.
- Instalar `Schwarck-Portal-v1.2.1-direct.apk` y/o subir `Schwarck-Portal-v1.2.1-play.aab` a Google Play Console siguiendo `mobile/GOOGLE_PLAY_FICHA.md`.
- Los avisos en un teléfono de verdad, con la cuenta real: activarlos en **Perfil › Notificaciones**, pulsar **Probar** y dejar la app cerrada un rato. Llegan al instante por Firebase (`docs/avisos-al-instante.md`); para compilar hace falta `mobile/google-services.json`, que no está en Git y se descarga de la consola de Firebase. Sin él tardan 15 minutos o más. Algunos fabricantes los frenan si no se quita el ahorro de batería a la app.
- Lo que solo vive en cada teléfono y no pasa por Supabase: tema, orden y accesos de Inicio, bloqueo con huella, búsquedas recientes, qué chats y avisos se han leído, y los ajustes de Nexus y de avisos.
- Pendiente menor de contrato/paridad: añadir a `shared/sync-contract.json` (y luego a `mobile/` si se necesita edición móvil) los campos JSONB nuevos del 16 dic (`Page.pinnedHome`, `Project.notifyMode`, `Task.currency`, `Task.recurrence`, `Task.notifyMode`, `Task.lastNotifiedAt`, `Expense.recurrence`).

### 2. Las correcciones de su revisión

El dueño revisó a mano las fases 1 a 3 y pidió cambios, que ya están hechos. Las fases 4 a 8, Campañas, Conexiones y la sincronización las está revisando. Lo que mande va antes que todo lo demás.

### 3. Poner al día el teléfono

Hecho el 13 de diciembre. El teléfono hace lo mismo que el escritorio y todo pasa por Supabase:

- **La sincronización** tiene las mismas reglas que `db.rs` y `sync.rs`. El núcleo está en `mobile/src/lib/sync/crm-sync-core.ts` y se prueba con `npm run test:sync`.
- **Los archivos** se suben al bucket `negocio` con su fila en `crm_files` (`mobile/src/lib/negocio-storage.ts`).
- **Pantallas nuevas:** Cobros y Mi negocio, con Perfil, Marca, Facturación, Formas de cobro, Biblioteca, Espacios, Archivos, Conexiones y Copia de seguridad.
- **Campos nuevos:** el Catálogo completo, campañas con objetivo, enlace y anuncios, y proyectos con espacio.
- **Avisos al momento** de todas las tablas que se sincronizan.
- **Lo último:** logos y documentos de marca, datos fiscales por espacio, filtro por espacio y copias automáticas diarias. Las reglas se prueban con `npm run test:ajustes`.

Falta probarlo con la cuenta del estudio: un mismo dato editado en los dos sitios no debe perder nada.

### 4. Repasar las migraciones antes de invitar a clientes al portal

Hecho el 12 y 13 de diciembre: todas las migraciones del repositorio están aplicadas. La última fue `20261204180000_portal_security_hardening.sql`, con el permiso del dueño. El escritorio y el teléfono comprueban sus tipos de archivo antes de subir. El revisor de seguridad no señala nada más que arreglar en el código. Queda una cosa que solo puede hacer el dueño: encender en el panel de Supabase la protección de contraseñas filtradas.

### 5. Conectar con Meta

Para publicar solo en Instagram y Facebook y traer los resultados. El diseño está en `PLAN_IMPLANTACION.md`, cápsula F12. Hace falta que el dueño:

- Cree la app de tipo Business en Meta y verifique el negocio.
- Tenga publicadas la política de privacidad y la dirección para pedir el borrado de datos.
- Grabe un vídeo corto por cada permiso, para la revisión de Meta.

Por nuestra parte: guardar las llaves cifradas en Supabase Vault, una tarea programada que publique a su hora lo que está en «Programado» y otra que traiga los resultados a `metrics`.

### 6. El conector MCP para toda la app

El dueño quiere que el conector toque todo, por partes y con su permiso para publicar cada una (decisiones del 14 de diciembre: permisos por conexión, borrar solo cuando lo pide y con baja suave, documentos hasta emitir y apuntar cobros sin tocar nunca uno emitido o firmado, y el portal incluido). La base ya admite todos los permisos (`20261214120000_negocio_conexiones_permisos.sql`).

1. **Hecho:** permisos por conexión, archivos y Marketing completo.
2. **Hecha y publicada (15 de diciembre, versión 7):** Ventas. Clientes, leads, catálogo con sus fotos, documentos en borrador con los cálculos del teléfono (probados con `shared/domain-fixtures/finance.json`), emitir (el número lo pone Supabase) y cobros con su recibo. Escribe por `negocio_conector_push` (`20261214150000_negocio_conector_push.sql`), que es `crm_sync_push` de las apps abierto solo a la llave del servidor.
3. **Hecha y publicada (15 de diciembre, versión 8):** Trabajo, Páginas y Dinero (`trabajo.ts`, `paginas.ts` y `dinero.ts`; lo común, en `comun.ts`). Proyectos, tareas, horas, el temporizador, facturar horas en borrador, páginas en Markdown, gastos con su recibo, proveedores, categorías y el resumen del mes. No necesita migración.
4. **Hecha y publicada (15 de diciembre, versión 9):** Mi negocio y el portal (`ajustes.ts` y `portal.ts`). Ajustes, espacios, archivos y, en cada portal, mensajes, peticiones, anuncios, reporte, recursos, reuniones, cifras, calendario y contactos. Con ella va `20261215120000_portal_papelera.sql`, ya aplicada.

El 28 de diciembre se repasó campo a campo contra la app y se añadió lo que faltaba (fila de ese día en `PLAN_IMPLANTACION.md`). Publicado ese mismo día con el commit `3abe5de` (versión 11 en Supabase) y, con los cambios de estado de los documentos, `111a38a` (versión 12). Para volver atrás, `3abe5de`.

Lo que se dejó fuera a propósito, porque un texto malicioso podría engañar a una IA conectada: cambiar los datos de una forma de cobro que ya existe, ponerla por defecto o elegirla en un documento, dar accesos a los portales y compartir documentos con los clientes. Todo eso se hace en la app.

En el portal, quitar algo lo borra de verdad (la web y el teléfono no miran `deleted_at`). Por eso el conector pasa por `portal_conector_quitar`, que guarda antes la fila en `private.portal_papelera`. En la migración está cómo recuperarla sin volver a avisar al cliente.

Cada parte suma sus permisos a `api_keys::SCOPES` del escritorio y a `ALL_SCOPES` del teléfono (`NegocioSistema.tsx`), sus herramientas con pruebas en `negocio-mcp/prueba.mjs`, y su apartado en `docs/guia-ia-negocio.md`.

### 7. Más adelante

- Entrada con OAuth en la API, para aplicaciones de terceros.
- Avisos en el teléfono con Firebase. Hace falta `google-services.json`.
- Widgets y accesos rápidos en Android (cápsula F9).

## Qué leer y cuándo

| Documento | Para qué |
|---|---|
| `PLAN_IMPLANTACION.md` | Las decisiones de fondo, los contratos y el registro de cada entrega |
| `docs/guia-ia-negocio.md` | La guía del Negocio: el conector y la API, para usarlos o dárselos a otra IA |
| `docs/api-negocio.md` | Solo la API |
| `desktop/PLAN_UX_COMPONENTES.md` | El kit, sus reglas y la lista de errores que cerró cada fase |
| `desktop/NOTA_TRASPASO.md` | Cómo se hizo cada pantalla del escritorio. Es del 11 de diciembre: lo que dice de atajos y de lo pendiente ya cambió |
| `mobile/README.md` | Cómo compilar el teléfono (APK directo, AAB Google Play e iOS) |
| `mobile/GOOGLE_PLAY_FICHA.md` | Ficha completa, textos, Seguridad de datos y requisitos para Google Play Console |
| `README.md` | La web y cómo se publica |
