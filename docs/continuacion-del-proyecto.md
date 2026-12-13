# Continuación del proyecto Schwarck

Para quien siga el desarrollo, sea una persona u otra IA. Dice qué hay, cómo se trabaja, qué reglas no se rompen y qué falta, por orden.

Escrito el 12 de diciembre de 2026 sobre `main`, commit `de0d140`.

## Prompt para empezar una sesión nueva

Pega esto como primer mensaje, con la carpeta del repositorio abierta:

```text
Vas a continuar el proyecto Schwarck. Háblame siempre en español claro, sin jerga.

Antes de tocar nada, lee docs/continuacion-del-proyecto.md entero y, de PLAN_IMPLANTACION.md,
la sección 2 y las primeras filas de la 6. Después mira git status y git log --oneline -10.

Reglas que no se rompen:
- Hazlo todo tú: no lances subagentes ni flujos con varios agentes.
- Pide mi permiso cada vez antes de publicar funciones, aplicar migraciones o borrar datos.
- Añade a git solo rutas concretas. Nunca git add -A, git stash ni git reset --hard.
- No escribas contraseñas, llaves ni datos de clientes: el repositorio es público.
- Sin emojis en el código ni en la interfaz. No actives datos de demostración.

Cuéntame en pocas líneas qué has entendido y por cuál de las tareas pendientes empezarías.
```

## Qué es

Un sistema para llevar el estudio: clientes, documentos, proyectos, tareas, horas, dinero, marketing y el portal de los clientes. Son dos aplicaciones y una base que las une:

| Pieza | Carpeta | Estado |
|---|---|---|
| Aplicación de Windows, en Rust con GPUI | `desktop/` | Activa. Es donde se trabaja ahora |
| Aplicación de teléfono, en React Native con Expo | `mobile/` | Activa, pero sin cambios desde el 5 de diciembre. Va por detrás del escritorio |
| Base de datos, entradas, archivos y funciones | `supabase/` | Activa. Proyecto `zblcnysojrogwbflived` |
| La web: portada, páginas de las apps y documentos públicos | `src/`, `index.html`, `worker/` | Congelada. Solo se corrige lo que se rompa |
| Lo que comparten las aplicaciones | `shared/` | `sync-contract.json` y los casos de prueba de las cuentas |

**La decisión de fondo:** la web dejó de ser el panel. Supabase es el puente y las dos aplicaciones son las que se usan. Cada una guarda primero en su propio equipo y después sincroniza.

**Cuidado con `main`:** cada subida a `main` publica la web sola en Cloudflare. Si tocas algo de `src/`, comprueba antes que compila.

## Reglas del dueño

1. **Todo en la misma sesión.** Sin subagentes ni flujos de varios agentes.
2. **Español claro.** Sin jerga y sin dar nada por hecho.
3. **Permiso expreso cada vez** para publicar funciones de Supabase, aplicar migraciones o borrar datos. Un «sí» vale para esa vez, no para la siguiente.
4. **Git con cuidado.** Se añaden rutas concretas. Nunca `git add -A`, `git add .`, `git stash`, `git checkout --` ni `git reset --hard`. Nunca se sube `desktop/target/`.
5. **`docs/continuar-con-neon.md` no se toca** ni se sube: es del dueño.
6. **`mobile/` se ha dejado sin tocar** durante el trabajo del escritorio. Antes de empezar ahí, confírmalo con él.
7. **Nada de datos de demostración** en la aplicación de verdad. Los de las capturas viven solo en las pruebas.
8. **Cero emojis** en el código y en la interfaz: solo iconos del kit.
9. **El repositorio es público.** Ni contraseñas, ni llaves, ni correos, ni datos de clientes.
10. **No se cierra su programa** ni se maneja su pantalla. Él hace la revisión a mano.

### Cómo le gusta la interfaz

- Sin zonas negras vacías: las tarjetas llenan el ancho y los paneles de una fila miden lo mismo.
- Pestañas con el indicador que se desliza. Los filtros y el buscador van en esa misma fila, a la derecha.
- Botones con su flecha y su menú cuando hay más de una acción.
- Widgets que se adaptan al ancho y al alto que se les da.
- Sin atajos de teclado.
- Un componente se escribe una vez y se usa en todas partes.

## Cómo se trabaja

### El escritorio

Desde `desktop/`, en una terminal con Rust en el `PATH`:

```bash
cargo check --workspace --all-targets --offline
cargo test --workspace --offline
```

Hoy pasan 282 pruebas. Para compilar el `.exe` y dejarlo en el Escritorio de Windows (unos 7 minutos):

```powershell
& ".\desktop\scripts\package-windows.ps1"
```

Si el programa está abierto, Windows no deja sustituirlo y la copia falla: el dueño tiene que cerrarlo. Después, compara la huella de los dos archivos con `Get-FileHash`.

**Ver las pantallas sin abrir la ventana.** Dibuja capturas con datos de mentira:

```bash
SCHWARCK_SHOTS="ruta/para/las/capturas" SCHWARCK_SHOTS_W=1700 SCHWARCK_SHOTS_ONLY="campana,sec-" \
  cargo test --offline -p schwarck-desktop --bin schwarck-desktop shots -- --ignored --nocapture
```

`SCHWARCK_SHOTS_ONLY` filtra por el principio del nombre. Mira siempre también un ancho estrecho (1000). Los nombres están en `shots.rs`.

### Las funciones y la web

```bash
node --experimental-strip-types supabase/functions/negocio-mcp/prueba.mjs
node --experimental-strip-types supabase/functions/negocio-api/prueba.mjs
npm run test:fixtures
npx vite build
```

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

Los archivos que más se usan:

- **Pantallas:** `marketing_campaigns.rs`, `marketing_hub.rs`, `marketing_view.rs`, `servicios_view.rs` (catálogo), `conexiones_view.rs`, `portal_view.rs`, `doc_editor.rs`, `dinero_view.rs`, `tasks.rs`.
- **Piezas compartidas que conectan el kit con la aplicación:** `shared.rs`. Mira aquí antes de dibujar nada: `count_tabs`, `card_grid`, `fill_grid`, `split_menu`, `more_menu`, `pick_menu`, `status_menu`, `search_in`.
- **Formularios:** `forms.rs` dice los campos, y `submit_modal` en `main.rs` los guarda.
- **Sincronización:** `sync.rs`, `autosync.rs` y `db.rs` en el núcleo; `sync_auto.rs` en las pantallas.

### Cómo añadir algo

- **Un campo nuevo en un dato:** en `models.rs`, con `#[serde(default, skip_serializing_if = …)]` para que lo vacío no viaje. Añádelo a `shared/sync-contract.json`.
- **Una pantalla o un panel:** las cuentas en `schwarck-core` con su prueba, y la pantalla con las piezas del kit.
- **Un formulario:** un `ModalKind` en `main.rs`, sus campos en `forms.rs` y su línea en `submit_modal`.
- **Una confirmación de borrar:** `request_delete` con un nombre de tabla propio, recogido en `confirm_delete_now`.

### El guardián

`desktop/crates/schwarck-desktop/tests/ui_metrics_guard.rs` cuenta las piezas dibujadas a mano y falla si suben. Los topes de hoy: `div()` 2705, `px()` 2189, colores sueltos 0 y alturas fijas 98. Si falla, usa una pieza del kit en vez de subir el tope. Al cerrar un trabajo, baja los topes a lo medido.

### Trampas de GPUI ya pagadas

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
| `negocio-mcp` | El conector para IA con el calendario de las marcas | 3 |
| `negocio-api` | La API con llaves para otras aplicaciones | 1 |
| `portal` | Cuentas y avisos del portal de clientes | 6 |
| `portal-mcp` | El conector para IA de cada portal | 3 |
| `public-doc` | La página pública de cada documento | 2 |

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

El detalle de cada entrega, con sus archivos y su commit, está en `PLAN_IMPLANTACION.md`, sección 6.

## Lo que falta, por orden

### 1. Comprobar con la cuenta real

Solo lo puede hacer el dueño. Nada de esto se ha visto funcionar fuera de las pruebas:

- La primera sincronización. «Cambios por subir», en Conexiones, debe quedar en 0.
- El conector: crear una publicación, cambiarla y quitarla.
- La API: crear una llave y hacer la primera petición.
- Que los cambios hechos en el ordenador lleguen al teléfono, y al revés.

### 2. Las correcciones de su revisión

El dueño revisó a mano las fases 1 a 3 y pidió cambios, que ya están hechos. Las fases 4 a 8, Campañas, Conexiones y la sincronización las está revisando. Lo que mande va antes que todo lo demás.

### 3. Poner al día el teléfono

`mobile/` tiene pendiente, de más a menos importante:

- **Los mismos fallos de sincronización que ya se corrigieron en el escritorio,** en `mobile/src/lib/sync/crm-sync.ts`: quita de la cola por id aunque el cambio se haya vuelto a tocar; al bajar pisa lo que está en la cola; un cambio malo frena su lote de 80; y los ajustes del negocio suben enteros. Copia la solución de `db.rs` y `sync.rs`, con pruebas.
- **Los campos nuevos:** de una campaña, `objective`, `url` y `ads`; del catálogo, `category`, `unit`, `taxed` y `archived`. Están en `shared/sync-contract.json`. Comprueba primero que guardar desde el teléfono no los borra.
- **Los espacios** (`spaceId`): el teléfono no los conoce.
- **Avisos al momento de Marketing:** hoy solo escucha documentos, proyectos, tareas, horas y leads.

Está terminado cuando un mismo dato se edita en los dos sitios y no se pierde nada.

### 4. Repasar las migraciones antes de invitar a clientes al portal

Comprueba que todas las del repositorio están aplicadas en el proyecto. Si falta alguna, pruébala en una rama de Supabase y aplícala con el permiso del dueño. Después, pasa el revisor de seguridad de Supabase y arregla lo que señale.

### 5. Conectar con Meta

Para publicar solo en Instagram y Facebook y traer los resultados. El diseño está en `PLAN_IMPLANTACION.md`, cápsula F12. Hace falta que el dueño:

- Cree la app de tipo Business en Meta y verifique el negocio.
- Tenga publicadas la política de privacidad y la dirección para pedir el borrado de datos.
- Grabe un vídeo corto por cada permiso, para la revisión de Meta.

Por nuestra parte: guardar las llaves cifradas en Supabase Vault, una tarea programada que publique a su hora lo que está en «Programado» y otra que traiga los resultados a `metrics`.

### 6. Más adelante

- Entrada con OAuth en la API, para aplicaciones de terceros.
- Que el conector pueda crear y cambiar campañas. La API ya puede.
- Avisos en el teléfono con Firebase. Hace falta `google-services.json`.
- Widgets y accesos rápidos en Android (cápsula F9).

## Qué leer y cuándo

| Documento | Para qué |
|---|---|
| `PLAN_IMPLANTACION.md` | Las decisiones de fondo, los contratos y el registro de cada entrega |
| `docs/guia-ia-negocio.md` | El conector y la API, para usarlos o dárselos a otra IA |
| `docs/api-negocio.md` | Solo la API |
| `desktop/PLAN_UX_COMPONENTES.md` | El kit, sus reglas y la lista de errores que cerró cada fase |
| `desktop/NOTA_TRASPASO.md` | Cómo se hizo cada pantalla del escritorio. Es del 11 de diciembre: lo que dice de atajos y de lo pendiente ya cambió |
| `mobile/README.md` | Cómo compilar el teléfono |
| `README.md` | La web y cómo se publica |
