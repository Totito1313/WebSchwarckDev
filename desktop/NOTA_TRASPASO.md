# Nota de traspaso (11 de diciembre de 2026)

Trabajo hecho desde una sesión en la nube (Linux), sin poder compilar el `.exe` ni abrir la ventana en Windows. Todo pasa `cargo check --workspace --all-targets --offline` (0 errores, 0 warnings) y `cargo test --workspace` en Linux. Al retomarlo en el PC conviene compilar en Windows y revisar a ojo lo de abajo.

## Commits

- `4f84ae0` — **Slider de zonas congelado.** La zona de arrastre de la ventana cubría toda la isla y se tragaba los clics. Ahora el logo y las zonas (izquierda) y los controles (derecha) se quedan su clic con `claim_island_clicks` en `main.rs`; el resto de la isla sigue arrastrando. Prueba: `island_click_tests`.
- `742cff4` — **Portal de clientes (Resumen y Portales).**
  - `schwarck-core/src/portal.rs`: la lógica pura (con 10 pruebas).
  - `schwarck-core/src/portal_io.rs`: la entrada con la cuenta del estudio y las llamadas a `portal_*`.
  - `schwarck-core/src/sync.rs`: `rest_select`, `rest_count`, `rest_insert`, `rest_update`, `rest_delete` y `auth_user`.
  - `schwarck-desktop/src/portal_view.rs`: la pantalla; se conecta en `go_section`, `close_floating_menus`, `confirm_delete_now` (`"__portal__"`) y tras «Entrar».

- `c81e31a` — **Portal de clientes › Accesos.** Lista de cuentas (función `portal`, acción `users`) con filtro y búsqueda; la ficha de la cuenta se despliega bajo su fila con estudio, roles, quitar/añadir a portales, contraseña nueva, enlace de acceso y borrar. Los avisos de confirmación pasan por `portal_confirmed` en `confirm_delete_now` (`__portal_leave__`, `__portal_pass__`, `__portal_user__`).

- `1f7fc14` — **Portal de clientes › Identidad.** Editor de marca y diseño con muestra del inicio al lado. Los textos (nombre, nombre en su app, bienvenida) se ponen en sus campos al dibujar (`portal_fill_inputs`, llamado desde `render` porque `set_value` necesita la ventana); «hay cambios» se calcula comparando con lo cargado, no con un indicador.

- `99871f0` — **Portal de clientes › Permisos.** `PermsDialog` como ventana propia (`ModalKind::PortalPerms`, dibujada por `render_perms_dialog`), para un portal (menú de su tarjeta) o para una persona en un portal (candado en su ficha de Accesos). La lógica de lo permitido está en `portal.rs` (`perms_draft`, `draft_allows`, `member_perm_note`, `preset_draft`, `same_draft`).

- `7e978c2`, `80144b4`, `432330d` — **Portal de clientes › Nuevo portal, Nueva cuenta, Datos de acceso y Conectar Claude.** Cada uno es su propia ventana (`ModalKind::PortalNew`, `PortalNewUser`, `PortalCreds`, `PortalClaude`) dibujada en `portal_view.rs` con `dialog_shell`. Los textos que se rellenan solos (al elegir cliente, un atajo de bienvenida o al abrir) van por `np_fill` y se ponen en `portal_fill_inputs`. Los permisos de una cuenta nueva usan `PermsDialog` con `for_new_user`, que al guardar vuelve a «Nueva cuenta» sin tocar la base. Los avisos de Claude son `__portal_mcp_new__` y `__portal_mcp_off__` en `portal_confirmed`.

- **Negocio › Mi negocio 1:1 con `MiNegocio.jsx`.** Reglas en `schwarck-core/src/negocio.rs`, pantalla en `schwarck-desktop/src/negocio_view.rs` (`NegocioUi` en `app.neg`). Los campos se llenan al dibujar (`neg_fill_inputs`, solo con la sección abierta; `neg_open` en `go_section` pide llenarlos de nuevo) y cada cambio guarda con `neg_put` (no guarda si no cambió nada). La antigua pantalla de ajustes del escritorio es ahora la pestaña «Escritorio» (`views::render_desktop_settings`). Quitar un documento de marca pasa por `neg_confirmed` (`__neg_file__`). Dependencia nueva: `image` (ya estaba en el lock por GPUI) para reducir el logo.

- **Negocio › Copia de seguridad.** Reglas en `schwarck_core::backup` (formato de archivo igual al de la web), pantalla en `copia_view.rs` (`CopiaUi` en `app.copia`). Las copias viven en `<carpeta de datos>/backups/` (junto a `schwarck_v2.db`) y desde el 11 de diciembre también en el bucket `negocio-backups` de Supabase (ver «Archivos, exportables y copias en Supabase»). `copia_view::startup` hace la automática del día y la de la carpeta en un hilo al abrir la app. Restaurar pide confirmación con el aviso de borrar (`__bk_restore__`, botón «Restaurar»). La carpeta elegida se guarda en `sync_meta` (es de este ordenador).
- **Negocio › Formas de cobro.** Pantalla y `PayForm` en `formas_view.rs` (`FormasUi` en `app.formas`, `ModalKind::PayEdit`). `open_modal(ModalKind::NewPayTemplate)` ahora abre `pay_open(None)`, así el editor de documentos (que pone `after_form = PayTemplate`) usa la misma ventana; `pay_submit` toma `after_form` y llama a `ed_after_pay_template`. El envío antiguo de `NewPayTemplate` en `main.rs` y su formulario en `forms.rs` quedaron sin uso (se pueden borrar). Las formas viejas que solo tenían `details` lo muestran como un dato «Detalle» al editarlas.
- **Inicio en los ajustes.** `load_home_layout`, `load_home_shortcuts` y `load_home_notes` (en `schwarck-core/src/models.rs`) leen `settings.home` y, si no hay, lo que había en `sync_meta` (`ui:home_*:v1`); los `save_home_*` escriben en los ajustes con `save_settings`. En `main.rs`, cada guardado de Inicio llama a `sync_biz_home` para copiar `home` a `self.biz`; si no, el siguiente `neg_put` o guardado del editor de documentos pisaría la disposición con la vieja. `refresh_data` vuelve a leer la disposición y los accesos. La galería usa `add_home_widget_from_gallery` (antes `toggle_home_widget_in_gallery`).
- **Negocio › Biblioteca.** Sección nueva `Section::Biblioteca`. Reglas en `negocio.rs` (`library`, `lib_filter`, `lib_move`, `lib_save_section`, `lib_save_block`, `lib_duplicate`, `lib_remove`, `lib_uses`), pantalla y ventanas en `biblioteca_view.rs` (`BibliotecaUi` en `app.lib`, `ModalKind::LibEdit` dibujada con `portal_view::dialog_shell`). Los campos de la ventana se crean al abrirla y se leen al pulsar «Guardar». Quitar pasa por `lib_confirmed` (`__lib_section__`, `__lib_block__`).

## Revisión de funciones y mejoras (11 de diciembre, tarde)

Alan pidió revisar cada pantalla, completar lo que faltaba y mejorar lo que valga la pena, con el diseño del kit Hero UI (no hace falta 1:1 con la web). Hecho desde la nube; nada probado en Windows.

- `3a63fd6` — **Barra, buscador y atajos.** La sincronización y la entrada ya no bloquean la ventana (hilo aparte). «Crear» de la barra crea lo de la sección en la que estás. El buscador (Ctrl+K) encuentra proyectos, tareas y páginas, tiene acciones («Crear…», comandos) y se maneja con flechas y Enter (`palette_sel`, `hero_list_item_sel` en `schwarck-ui`). Atajos: Ctrl+N crea, Ctrl+1..6 cambia de zona, F5 o Ctrl+R sincroniza. Cada zona recuerda su última sección (`ui:zona:<area>` en `sync_meta`).
- `348e713` — **Ventas.** PDF con los datos de Mi negocio (`PdfBrand` en `schwarck-pdf`: nombre, lema y contacto; antes iba fijo «Schwarck Developer»), cliente tal como quedó en el documento, notas con salto de línea, «… y N líneas más», sin filas a cero y con la etiqueta de impuesto del documento. Cliente: «Estado de cuenta» en PDF, «Recordar el pago» por WhatsApp (con el nombre del negocio y el saldo en Bs. si hay tasa) y «Cotización» / «Factura» nuevas para ese cliente. Cobros: botón de WhatsApp en cada factura abierta. Documentos: «Duplicar» y «Ver en PDF» en el menú. Leads: la vista (lista o tablero) se recuerda. CSV de leads y documentos con más columnas, a Descargas y copiado. Los PDF se guardan en `<carpeta de datos>/pdfs` y se abren con `cx.open_url(file://…)` en lugar de `cmd /C start`. Los errores al guardar ahora avisan en vez de perderse.
- `8fd858e` — **Trabajo.** Al cerrar la ventana o salir se guarda lo pendiente (página abierta, lead, notas de Inicio y el documento en edición: `flush_before_quit`, enganchado con `on_window_should_close`). Renombrar una página pone al día los enlaces de sus tareas también al cerrarla o cambiar de página (`page_apply_rename`). Horas: aviso «Ya está en la factura …» al editar una entrada facturada. Tarea: «Duplicar la tarea» en «Más». Proyecto: la actividad muestra también las notas del registro (tarea borrada, cambios de estado).
- `590604c` — **Marketing.** Los grupos de hashtags de la marca salen como chips bajo «Hashtags» y se suman con un clic sin repetir. Los resultados suben y bajan de 10 en 10 con Mayús. Escribir en la pieza o en la marca guarda solo esa fila, sin releer toda la base en cada tecla.
- `1379710` — **Gastos.** «Repetir hoy» en la barra de los gastos marcados (copia con fecha de hoy, sin el recibo). Fuera dos funciones sin uso.

- `51e3555` — **Limpieza.** Fuera el formulario viejo de formas de cobro (`NewPayTemplate` abre siempre `PayForm`). Si la marca elegida en Marketing se borra o no está en el espacio que se ve, el filtro vuelve a «Todas».
- `53ac06b` — **Isla y buscador.** Cada aviso de la campana abre lo suyo (factura, lead, tarea, Horas, Marketing) y se descarta con la X (`open_notification`, `dismiss_notification`). Textos de los avisos con el importe en su moneda, el estado de la tarea en español y su fecha. El buscador cambia de espacio («Ver GTC», «Ver todos los espacios») y la lista se desplaza hasta la fila elegida con las flechas (`palette_scroll`).
- **Clientes.** El menú de cada fila tiene «Escribir por WhatsApp» (si hay teléfono) y «Nueva factura».

Comprobar en Windows, además de lo de abajo:

- Que cerrar la ventana con la X guarda la página o el documento abiertos (el gancho de cierre no se probó en una ventana real).
- Que «Ver en PDF», «Estado de cuenta» y «Recordar el pago» abren el PDF y WhatsApp con la app del sistema.
- Que el elemento elegido en el buscador se ve al bajar con las flechas (ahora se desplaza con `scroll_to_item`; sin probar en una ventana real).
- Que el clic en la X de un aviso no abre también el aviso.
- Que la barra de Gastos con cuatro botones cabe en pantallas estrechas.

Ideas que necesitan `main.rs` (el hilo de Espacios trabaja ahí ahora): un filtro en Horas (todas, sin facturar, facturadas) y Ctrl+F para el buscador de cada lista. Subir archivos (fotos, recibos, logos) sigue en el panel web: el escritorio no tiene la sesión que piden `/api/admin/crm/files`, y guardarlos en el almacén `negocio` de Supabase haría que la web no los viera; es una decisión de Alan. El estado de cuenta suma en dólares (no hay un modelo de moneda por cliente). `catalog_view.rs` es el muestrario del kit para desarrollo, con avisos de ejemplo a propósito.

## Sin verificar

- Compilación en Windows y el `.exe`.
- El clic del slider en una ventana real (solo hay prueba de GPUI en Linux).
- El aspecto de la pantalla del Portal (tamaños, rejilla de tarjetas, menús que se salen del borde).
- Ninguna llamada real a Supabase: entrada como administrador, resumen, peticiones, «Sincronizar ahora», igualar datos, «Mandar al reporte», archivar y borrar. Revisar que los nombres de columnas coincidan con las migraciones `supabase/migrations/*portal*` si algo falla.

## Pendiente o simplificado respecto a la web

- Nuevo portal: los pasos del `Stepper` no se pueden pulsar para saltar (se va con «Siguiente» y «Atrás»).
- El desplegable «Portal» de «Nueva cuenta» es un menú dentro de la ventana: comprobar en Windows que se abre encima y que el clic no lo cierra antes de elegir.
- «Contraseña nueva» de Accesos sigue enseñando la contraseña en la ficha, no en «Datos de acceso» como la web.
- Los avisos «¿Cambiar la dirección?» de Claude salen en rojo (en la web es de advertencia).
- Permisos: las pestañas de grupo llevan la cuenta `n/total` en el texto, sin la pastilla aparte de la web.
- Identidad: sin subir ni quitar logo e imagen del inicio, sin selector de color libre (solo los 12 de la marca) y con una muestra en lugar de la app real. Las fuentes de la muestra (Poppins, Fraunces…) solo se ven si están instaladas en Windows.
- El aviso de «¿Contraseña nueva…?» sale en rojo (el `AlertDialog` del escritorio es siempre de borrar); en la web es de advertencia.
- Se reconoce «eres tú» comparando el correo, no el id de la cuenta.
- «Mandar al portal» es una lista para marcar dentro de la tarjeta, no un diálogo.
- Sin el QR «En el teléfono», sin logos de portal (salen las iniciales), sin «Desconectar» y sin el flujo «Crear cuenta» de la tarjeta de conexión.
- El botón «Crear» de la sección sigue siendo «Nuevo mensaje» (Chat v3).
- Copia de seguridad: el aviso de restaurar usa el estilo de borrar (rojo) y no el ámbar de la web; iconos sustituidos porque no están en el kit (escudo con exclamación por el triángulo, servidor por el disquete, nube por la nube con check, carpeta abierta por la carpeta, reloj con flecha por el reloj); «Restaurar desde archivo» y elegir carpeta usan el diálogo del sistema; no hay esqueletos de carga (las copias se leen al entrar).
- Formas de cobro: el botón de copiar de cada dato aparece al pasar el ratón por la fila (como `group-hover`); no hay vista previa del QR en la tarjeta (la web tampoco la tiene).
- Biblioteca: los tipos de sección son botones sueltos (no un `ToggleButtonGroup`), el texto de cada tarjeta se corta por alto (sin «…» de `line-clamp-4`) y «Bloque de propuesta» abre un menú propio.
- Inicio: el escritorio tiene cosas que la web no tiene y se dejaron como estaban: menú con clic derecho en cada widget (tamaño, personalizar, ocultar), tres vistas en «Horas de la semana» (gráfico, mixto, diario) con un enlace «Horas», el ancho de los widgets que se anima al cambiar de tamaño, los filtros (Todas, En curso, Hoy) y la selección múltiple con barra de acciones en «Mis tareas» y «Por cobrar», el Temporizador con selector de tarea, pomodoro, facturable y +15m/+30m/+1h (la web solo tiene Pausar/Seguir/Parar y arrancar con una tarea en curso), y «Proyectos en curso» como tarjetas con hitos, Play y Facturar (la web: nombre, estado, barra de avance, tareas hechas/total, horas y por cobrar, hasta 5). Ya usan los datos y textos de la web: Cifras, En qué se fue, Para hoy, Lo último que pasó (faltan vistas y firmas de documentos públicos, que el escritorio no guarda), Próximos días, Documentos recientes, Mis tareas (qué tareas salen), Embudo, Accesos y los avisos vacíos. Alan decidió el 11 de diciembre dejar esos extras como están.
- Mi negocio: las otras versiones del logo y los documentos de marca ya se suben desde aquí a Supabase Storage; los que se subieron antes en el panel web se siguen abriendo desde la web y quitarlos no borra el archivo del almacén web. El color se cambia con su código o con los 12 de la marca, sin la zona de color libre. La tarifa por hora y el porcentaje van con botones − y +, sin escribir el número. Las fuentes del selector se ven todas en Inter. Comprobar en Windows que el logo (PNG, JPG, WebP o SVG) se ve en la ficha y en la muestra.

## Siguiente

El Portal de clientes, toda la zona Negocio (Mi negocio, Formas de cobro, Biblioteca y Copia de seguridad) e Inicio (disposición, galería y textos) están completos salvo lo de arriba. Todas las pantallas tienen ya su parte en `PLAN_IMPLANTACION.md` §6. Todas las pantallas de `src/ui/negocio/screens/` tienen ya su versión en el escritorio. Lo que queda es compilar y probar en Windows: abrir cada pantalla, revisar lo de la lista de arriba y corregir lo que falle.

## Espacios por frente (11 de diciembre)

Alan eligió organizar el trabajo en «espacios», uno por frente: GTC (solo tareas y horas, sin facturar desde la app), PBR, FFH y TSM (los tres de Patricio Fernández, un cliente con tres datos fiscales) y Estudio (trabajo interno, un proyecto por producto).

- Núcleo: `schwarck-core/src/spaces.rs`. Cada proyecto, tarea, hora, documento, gasto, lead, campaña, publicación y página lleva `spaceId` en su JSON. Las tareas, horas y documentos toman el espacio de su proyecto; al mover un proyecto se mueven con él.
- Escritorio: en la isla, a la izquierda de la lupa, un botón con el espacio que se ve (Todos, GTC, PBR, FFH, TSM o SCH). Atajos Alt+0 (todos) y Alt+1 a Alt+5 (Ctrl+1..6 sigue siendo de las zonas). Lo nuevo nace en el espacio que se ve. Cada proyecto tiene junto al estado un menú para cambiarlo de espacio. En los espacios sin facturación no sale «Facturar horas».
- Supabase: la migración `supabase/migrations/20261211120000_crm_spaces.sql` ya está aplicada en el proyecto (11 dic, versión remota 20261211065959). Están `crm_spaces` con los cinco espacios, `crm_space_members`, `space_id` y sus reglas en las nueve tablas, y `crm_sync_pull`/`crm_sync_push` con `crm_spaces`. El próximo pull del escritorio trae los espacios y libera la cola de cambios de espacios. Probado con un push y un pull deshechos al final; sin probar desde la app en Windows.
- Supabase: la migración del repo `20261204180000_portal_security_hardening.sql` no aparece en la lista de migraciones aplicadas del proyecto. No la he aplicado; conviene revisarla.
- Probar en Windows: que el botón del espacio abre su menú bajo la isla y en su sitio, que Alt+número no hace nada raro en Windows y que al cambiar de espacio todas las pantallas se filtran.
- Escalable (pedido de Alan): pantalla **Negocio › Espacios** (`spaces_view.rs`) con los espacios en árbol. Se puede crear un espacio o una subdivisión (botón +, hereda lo del padre), editar todo (nombre, clave, dentro de qué espacio, grupo, color, si se factura, interno, moneda, tarifa, presupuesto, cliente y los datos fiscales con los que factura ese espacio, que se guardan como `billingProfiles` del cliente con su `spaceId`), archivar o recuperar, y quitar. Quitar uno con cosas abre «Quitar X» para elegir a qué espacio pasa todo (proyectos con sus tareas, horas y documentos, gastos, leads, campañas, publicaciones, páginas, marcas y subdivisiones). En la isla las subdivisiones salen con sangría y hay «Gestionar espacios…».
- Subdivisiones: `parentId` en el espacio. Elegir un espacio muestra también lo de sus subdivisiones (`filter_snapshot_in`); la migración da a un miembro de un espacio acceso a sus subdivisiones (`private.space_and_ancestors`). Los atajos Alt+1..9 siguen el orden del árbol, sin archivados.
- Probar en Windows también: la pantalla Espacios, el formulario (16 campos, cabe con desplazamiento) y la sangría del menú «Dentro de».

## Pulido de interfaz: onda, sombras de scroll y menús (11 de diciembre)

Componentes nuevos en `schwarck-ui/src/feedback.rs` (con 3 pruebas):

- `.ripple(color, radio)` y `.pressable(hover, radio, p)`: onda al pulsar (560 ms) y opacidad al presionar. Ya la llevan todos los botones del kit (`button` y sus atajos, `icon_button`, `close_button`, `toggle_button`, segmentos de grupo, `tab_item`, `dropdown_item`, ítems de listbox, combobox y calendario, `stepper_btn`, `hero_tag`, botones de la barra de acciones de la tabla…) , 44 botones sueltos de las pantallas que no tenían ni hover ni gesto al pulsar y 9 botones propios de pantallas (editor, hojas, tareas, portal, páginas).
- `scroll_shadow(id, div_con_scroll, eje, color_de_fondo)`: degradado en el borde por donde queda contenido. Puesto en 26 zonas de las pantallas y 4 del kit: tablas anchas (Clientes, Documentos, Tareas en lista, Leads en lista, Dinero), tableros (Tareas, Leads, Marketing), listas de selectores y paleta, cuerpos de modales y diálogos, panel del editor de documentos y el scroll principal.
- `keep_in_window(...)`: mueve el popover para que no se salga de la ventana (margen 8 px). Puesto en `popover_surface`, el combobox y el menú contextual del kit. Los menús que ya usan `anchored()` se voltean solos.

Falta ver en Windows (en Linux solo compila y pasan las 179 pruebas):

1. La onda en botones píldora y en los extremos de los grupos de segmentos: que no se salga de las esquinas redondeadas.
2. El color de cada sombra de scroll contra su fondo: en modales es `p.overlay`, en tablas `p.surface` con radio 16 y en tableros y scroll principal `p.bg`. Si se ve una franja de otro color, cambiar el último argumento de `scroll_shadow`.
3. La sombra de arriba del scroll principal debajo de la isla superior: que no tape nada.
4. Abrir un select, un combobox y un menú contextual junto al borde derecho e inferior de la ventana: deben quedar dentro.
5. Botones de texto sin caja (enlaces tipo «Ver todo», migas de pan, casillas de selección de filas) se dejaron sin onda a propósito.

## Archivos, exportables y copias en Supabase (11 de diciembre)

Alan pidió que todo pase por Supabase y tenga copia allí, con los archivos en buckets y su enlace guardado, pensando también en la vista del teléfono y la app de React Native.

- Migración `supabase/migrations/20261211130000_crm_files_storage.sql`, **aplicada** en el proyecto SchwarckDevWeb el 11 de diciembre. Crea tres buckets privados, solo para administradores: `negocio` (recibos, fotos, logos, marca, imágenes de páginas; 50 MB), `negocio-exports` (PDF, CSV, xlsx, json, zip, png) y `negocio-backups` (copias). Y la tabla `crm_files` (una fila por archivo: bucket, ruta, nombre, tipo, tamaño, sha256, `kind`, `owner_table`/`owner_id` de la fila que lo usa, `space_id`, `meta`), con RLS de estudio y en Realtime. El portal sigue con su bucket `portal`.
- Contrato: `shared/sync-contract.json` 2.2.0, secciones `buckets` y `files`. Así lo leen la web y la app del teléfono igual que el escritorio:
  - En una fila, un archivo es `{id, bucket, path, type, name, size}` (como el recibo de un gasto); en un campo de texto (foto del catálogo, logo de marca, imagen de marketing o de una página) es `storage://bucket/ruta`.
  - Los enlaces no se guardan: se firman al leer con `POST /storage/v1/object/sign/{bucket}/{ruta}` (una hora).
  - Rutas: `{carpeta}/{año}/{mes}/{id}.{ext}`; PDF de documento `docs/{docId}/{id}.pdf`; exportables `exports/{año}/{mes}/{id}-{nombre}.{ext}`; copias `backups/{año}/{mes}/{id}.json`.
  - `crm_files` se sincroniza por PostgREST con su propio cursor (`files:cursor:v1`), no por `crm_sync_pull/push`.
- Núcleo: `schwarck-core/src/storage.rs` (`FileRef`, rutas, `stage_file`, cola `media_outbox`, `flush_media`, `pull_files`, `sign_object`, `download_object`). Funciona sin conexión: el archivo se copia a `<carpeta de datos>/media/`, su fila entra en local y se sube en la siguiente sincronía (`sync_crm` llama a `flush_media` y `pull_files`; `SyncReport` trae `files_sent` y `files_waiting`).
- Escritorio: `schwarck-desktop/src/files.rs` (`UploadSpec`, `pick_and_stage`, `stage_bytes`, `keep_export`, `open_stored`, `open_stored_uri`, `local_copy_of`). Conectados: recibo de gasto, foto del catálogo, logos extra y documentos de Mi negocio, logo e imágenes de marca en Marketing, portada, bloques de imagen y PDF, archivos soltados y capturas pegadas en Páginas. Cada PDF (documento, estado de cuenta) y cada CSV exportado deja copia en `negocio-exports`; el PDF de un documento reemplaza al anterior (`owner_table = crm_docs`, `kind = doc_pdf`). Cada copia de seguridad se sube a `negocio-backups` con sus cifras en `meta.backup`; Copia de seguridad marca «En Supabase» y tiene «Solo en Supabase» para bajar y restaurar las de otro equipo.
- Sin probar: ninguna subida, bajada ni firma real contra Supabase (no hay sesión en la nube), nada en Windows. Al probar: subir un recibo sin conexión y ver que sube al sincronizar; abrir uno desde otro equipo (debe firmarse); que la isla o el aviso de sincronía no se quejen si el bucket rechaza un tipo de archivo.
- Falta en la web: el panel y los documentos públicos aún no entienden `storage://`. La web, el renderizador de documentos públicos y la app del teléfono tienen que firmar esas rutas (con la sesión del estudio, o con una función de servidor para lo público) antes de mostrarlas. Hasta entonces, una imagen subida desde el escritorio no se ve en la web.
- Portal de clientes: sus imágenes siguen en el bucket `portal` y se suben desde la web.

## Añadidos útiles: búsqueda, resúmenes de horas y cuentas por espacio (11 de diciembre)

- **Ctrl+F** lleva al buscador de la lista abierta (Leads, Clientes, Propuestas, Cotizaciones, Facturas, Catálogo, Tareas, Gastos). Solo sin ventanas encima (`section_has_search` y `on_key_down` en `main.rs`).
- **Resumen de horas para pegar**: en Horas, «Semana pasada», «Esta semana» y «Este mes» copian un texto con el total, cada proyecto y sus tareas (con notas) y el reparto por día (semana) o por semana (mes). Respeta el espacio elegido y lo pone en la cabecera (p. ej. «· GTC»). También en Ctrl+K: «Copiar horas de esta semana / la semana pasada / este mes / el mes pasado». Código: `week_report`, `month_report` y `period_report` en `hours.rs`, con prueba.
- **Estado de cuenta y recordatorio por espacio**: con un espacio elegido, el PDF de estado de cuenta y el recordatorio de WhatsApp de un cliente cuentan solo las facturas de ese espacio y usan sus datos de facturación (las tres empresas de Patricio). `spaces::statement_in_space` en `schwarck-core` (con prueba) y `statement_in_view` en `main.rs`. Con «Todos» sale como antes.
- **Sincronizar (F5) también sube archivos pendientes**: si quedaron archivos sin subir (sin conexión o sin sesión), suben tras un sync correcto.
- Por probar en Windows: que Ctrl+F no choque con el buscador de Ctrl+K ni con campos con foco, y el portapapeles con acentos.

## Segundo repaso de interfaz: avisos al pasar el ratón, atajos y memoria de la ventana (11 de diciembre)

- **Avisos al pasar el ratón** (`schwarck-ui/src/tooltip.rs`): `HeroTooltip` y el rasgo `Tip` (`.tip(texto, p)` y `.tip_kbd(texto, tecla, p)`). Unos 45 botones de solo icono los tienen; los cinco `Tooltip` de gpui-component pasaron al del kit. Ojo: GPUI admite un solo `.tooltip()` por elemento (falla en debug si se ponen dos).
- **Hoja de atajos** (`shortcuts_view.rs`): Ctrl+/ o F1, desde el menú de la cuenta («Atajos de teclado») y desde el buscador («Ver atajos de teclado»). Esc la cierra.
- **Se abre donde se dejó:** la última sección (`ui:ultima_seccion`) y el tamaño de la ventana, maximizada o no (`ui:ventana`, se guarda al salir). La posición no se guarda: se centra siempre.
- **La isla:** un nombre largo se corta con «…» y no ensancha la isla.

Para mirar en Windows:
- Que el aviso se vea bien en tema claro y oscuro y no tape el botón.
- Que Ctrl+/ llegue como «/» con el teclado en español (si no, F1 sirve igual).
- Que al abrir vuelva a la sección y al tamaño de la última vez, y que maximizada abra maximizada.

Tercer repaso (mismo día):
- **Tab y Mayús+Tab** pasan de un campo al siguiente en toda la app (antes Tab no hacía nada). Con una ventana encima (formularios, buscador, diálogos) el foco da la vuelta dentro de ella: la ventana va envuelta en `modal_scope`. Dos pruebas lo cubren (`tab_focus_tests`).
- **Subidas:** el botón de sincronizar de la isla gira también mientras se suben archivos y dice qué hace al pasar el ratón; en Negocio › Archivos lo que está en cola pasa a «Subiendo…».
- **Espacios:** la fila se ilumina al pasar el ratón, un nombre largo se corta con «…» sin mover los conteos, y el botón de archivar dice «Sacar del archivo» en uno archivado.

Para mirar en Windows: que Tab recorra los campos de un formulario en orden y que el último vuelva al primero; que clicar dentro de un formulario y luego pulsar Esc lo siga cerrando.

## Archivos y «Por espacio» (11 de diciembre, tarde)

- **Negocio › Archivos** (`archivos_view.rs`, nueva sección entre Biblioteca y Copia): todo lo de `crm_files` (recibos, logos, fotos, PDF de documentos, exportables, imágenes de Páginas y copias), con vistas Todos, Imágenes, PDF, Exportables, Copias y Por subir, búsqueda (Ctrl+F) y filtro por espacio. Cada fila dice de qué ficha sale y si está en este equipo («En Supabase»), solo en el servidor («Solo en Supabase») o en cola («Por subir»). Tocar abre (copia local o enlace firmado); botones «Copiar enlace» (firmado, una hora) y «Mostrar en la carpeta». Arriba, «Subir pendientes».
- Los archivos nuevos guardan el espacio elegido al subirlos (`space_id` de `crm_files`, columna que ya existía).
- **Dinero › Cobros › Por espacio** (solo con «Todos»): una fila por espacio de primer nivel con horas, cobrado y gasto del mes (con su presupuesto si tiene) y lo que falta por cobrar con cuántas facturas van tarde. En espacios sin facturación (GTC) el dinero sale «—». Tocar una fila elige ese espacio. Lógica en `spaces::figures_by_space` (con prueba).
- Por probar en Windows: «Mostrar en la carpeta» (`cx.reveal_path`) y que el enlace firmado se abra en el navegador.

## Presupuesto y tarifa del espacio (11 de diciembre, tarde)

- **Gastos › presupuesto del mes**: con un espacio elegido que tenga presupuesto mensual (Negocio › Espacios), Gastos enseña una barra con lo gastado este mes, cuánto queda o cuánto te pasaste (verde, ámbar desde el 80 %, rojo pasado). `budget_card` y `budget_text` en `dinero_view.rs`, con prueba.
- **Proyectos nuevos con la tarifa y moneda del espacio**: el asistente de Nuevo proyecto empieza con la tarifa por hora y la moneda del espacio (si las tiene) y las cambia al elegir otro espacio, salvo que ya las hayas tocado. `space_project_defaults` y `wizard_follow_space` en `projects.rs`.

## Cierre del mes, temporizador olvidado y entregas atrasadas (11 de diciembre, noche)

- **Cierre del mes** (Cobros, botones «Cierre de este mes» y «Cierre del mes pasado», y en el buscador «Copiar cierre…»): copia horas, facturado, cobrado, gastado, lo que queda y lo que falta por cobrar hoy; con «Todos», una línea por espacio con movimiento (los que no facturan, como GTC, solo horas y gasto). `month_close` y `month_close_text` en `schwarck-core/src/spaces.rs`, con prueba; `copy_month_close` en `dinero_view.rs`.
- **Temporizador olvidado**: si lleva 8 h o más, o empezó otro día con más de una hora, Horas avisa y ofrece «Parar y corregir», que lo guarda y abre el registro para ajustar el tiempo. `forgotten_timer` y `stop_and_fix_timer` en `hours.rs`.
- **Horas › Ver 30 días más**: la lista ya no se queda en los 30 días más recientes (`hours_days` en `main.rs`, `hours_data_n`).
- **Proyecto con la entrega pasada**: en la página del proyecto, un aviso con los días de atraso y las tareas abiertas (no sale si está completado o en pausa). `late_delivery` en `projects.rs`, con prueba.
- **Archivos de cada factura y cliente**: la página de un documento y la de un cliente tienen un panel «Archivos» con sus PDF y exportables guardados en Supabase (Abrir, Copiar enlace, Mostrar en la carpeta). `owner_items` y `owner_files_panel` en `archivos_view.rs`, con prueba.
- **Recibo desde la lista de Gastos**: el clip de cada gasto abre su recibo sin entrar al formulario.

## Gastos fijos, repetir facturas y cómo cierra el mes (11 de diciembre, noche)

- **Gastos › «Se repiten cada mes»**: los gastos que estuvieron los dos meses anteriores (mismo proveedor, o mismo concepto si no hay proveedor) y aún no están en el mes actual. «Apuntar hoy» en cada uno y «Apuntar todos»: copia con fecha de hoy y sin recibo. No sale mientras hay búsqueda. `missing_recurring` en `dinero.rs` (con prueba), `recurring_card` y `expenses_log_again` en `dinero_view.rs`.
- **Facturas › «Repetir el mes que viene»** (menú de la fila y flecha del botón principal de la ficha; no en anuladas): borrador nuevo con fecha y vencimiento un mes después de la original, y los meses escritos en líneas y notas pasados al siguiente («Hosting noviembre» → «Hosting diciembre», «diciembre 2026» → «enero 2027»). Se abre en el editor para revisar y emitir. `repeat_next_month`, `add_months_iso` y `next_month_words` en `editor.rs` (con prueba); `repeat_doc_next_month` en `models.rs`.
- **Inicio › widget «Cómo cierra el mes»** (se añade desde «Añadir widget»; no está en la disposición por defecto): cobrado y gastado del mes, facturas emitidas que vencen hasta fin de mes (vencidas incluidas) y gastos fijos sin apuntar, con la cifra de cierre prevista. `month_outlook` en `dinero.rs` (con prueba); `monthend` en `HOME_WIDGET_SIZES`.
- **Proyectos › lista**: cada tarjeta con la entrega pasada dice «La entrega era hace N días» y la cabecera cuenta cuántos hay. `late_days` en `projects.rs` (con prueba).
- **Clientes › «Sin facturar»**: en la página del cliente, sus proyectos con horas o tareas de precio fijo terminadas fuera de factura, con el importe y «Facturar» (que abre Facturar horas). En espacios sin facturación (GTC) solo se informa.
- Por mirar en Windows: que el widget nuevo se pueda añadir y guardar en Inicio, y que «Repetir el mes que viene» abra el editor con el borrador.

## Cuarta ronda de interfaz y nuevo «Crear» (11 de diciembre, madrugada)

Solo visual, sin atajos nuevos. Probado en Linux (cargo test: 105 + 74 + 22); en Windows falta mirarlo a ojo:

- **Gráficas**: las barras y líneas crecen desde la base al aparecer o al cambiar el dato; la dona se dibuja en barrido; los anillos, medidores y barras de progreso (proyectos, tareas, marketing, cobro de documentos, hitos) se rellenan. Revisar que no parpadean al pasar el ratón (la animación solo se repite si cambian los datos).
- **Filas**: las de las tablas (tareas, documentos, clientes, catálogo) y las tarjetas del tablero entran escalonadas al abrir la pantalla. Las tarjetas del tablero se elevan con sombra al pasar el ratón.
- **Tooltip** del kit con fundido corto. **Aviso flotante** con una línea fina que marca el tiempo y salida animada. **Velo** de las ventanas emergentes con fundido.
- **Panel «Crear»** (flecha del botón Crear): espacio a la vista arriba (tocarlo abre el selector), tarjeta grande con lo de esta pantalla y otra con lo que más se crea, resto por zonas con icono de color y una línea de ayuda; facturar sale apagado en un espacio sin facturación. Mirar que cabe en la ventana a 1280 px de ancho.
- **Formularios de creación** con el icono y el color de su zona en la cabecera.
- **Espacio de lo nuevo**: tareas sin proyecto, documentos, gastos, leads, publicaciones y páginas creados con un espacio a la vista se quedan en él. Con «Todos» no cambia.
- Arreglo: un dato no finito (0/0) en una gráfica ya no rompe el trazo.

## Lista de Alan de problemas de UX, primera tanda (12 de diciembre)

**La app ya no tiene atajos de teclado.** Alan lo pidió porque Alt+2 escribe @ en su teclado. Quedan solo Tab (mover el foco en formularios) y Esc (cerrar). Fuera: Ctrl+K, Ctrl+N, Ctrl+1..6, Alt+0..9, Ctrl+F, F1/Ctrl+/ (y su hoja, `shortcuts_view.rs` borrado), F5/Ctrl+R, Ctrl+B/I en Páginas y Ctrl+Intro en comentarios. Lo que dicen las secciones de arriba sobre atajos ya no vale. **No añadir atajos ni nada de teclado.**

Componentes compartidos en `shared.rs` (usarlos en vez de dibujar otro):
- `segmented(...)`: selector en píldora deslizante (Track). Ya en Horas, Calendario/Copys, Gastos y Biblioteca.
- `copy_menu_button(...)`: un botón «Copiar ▾» con desplegable que dice qué copia y de qué fechas, y aviso al copiar. Ya en Horas (semana, semana pasada, mes, mes pasado) y en Cobros (cierre de este mes y del pasado).
- `BOARD_SHADOW`: ancho de la sombra de los tableros que se deslizan de lado.

Arreglos:
- **Tableros que no se deslizaban** (Marketing › Tablero, Leads › Embudo, Tareas en tablero y la tira del repaso del mes): la fila de columnas tomaba el ancho de la caja, así que el scroll medía cero y no había ni deslizamiento ni sombra. Ahora la caja es `flex()` y la fila `flex_none()`. Prueba: `mk-board-cols` más ancho que `mk-board-scroll`.
- Aviso (toast): la línea de progreso va dentro de la tarjeta como barra fina, no pegada al borde y cortada por la esquina.
- El stepper (`number_stepper`) ya no se estira a todo el ancho (copias automáticas).
- **Gastos** usa la misma tabla que Ventas › Facturas (`data_grid_shell`, `expenses_grid` en `dinero_view.rs`): cabecera con «marcar todos», columnas Gasto, Categoría, Fecha e Importe, y los meses como filas de grupo con su total.
- **Un solo sistema de widgets** (`widget_grid.rs`): Inicio, Marketing › Resumen y Portal › Resumen usan las mismas piezas (`edit_banner`, `edit_pill` con tamaños, X y flechas, `resize_handle` lateral para cambiar el ancho arrastrando, `drag_preview`, `dot_gap` con fondo de puntos y `edit_canvas`). El arrastre de tamaño de todos pasa por `on_widget_resize_move` (`ResizeTarget::Home` o `Board`). No dibujar otra barra de edición.
- Tamaños: XS=3, S=4, M=6, L=8, XL=12 columnas (`widget_grid::span`). Los widgets de lista aceptan XS; Cifras, Entradas y salidas y Horas de la semana aceptan de S a XL; Marketing y Portal también ganaron tamaños. Fuera de «Personalizar», `fill_spans` estira el último widget de una fila incompleta para que no quede hueco negro. Ojo: la web no conoce XS y, si lee un diseño con XS, lo vuelve a su tamaño por defecto.
- Los widgets crecen al alto de su vecino de fila: el cuerpo de `widget_pro` es columna flexible, las gráficas (`charts.rs`) usan `min_h` y `flex_1`, y Cifras usa `kpi_group_cols` (4 columnas en XL, 2×2 en L y M, una debajo de otra en S). Prueba: `home-slot-kpis` y `home-slot-week` miden lo mismo y la fila de abajo llega al borde.
- La rueda ya no se queda atascada sobre un widget en «Personalizar» de Marketing y Portal: la capa de arrastre usa `block_mouse_except_scroll()` en vez de `occlude()`.
- `shared::status_menu(...)`: el estado que se cambia en su sitio (píldora con color y flecha, menú con todos los estados y el actual marcado). Abierto se guarda en `app.status_menu` por clave (`cmp-<id>`). Ya en Campañas (tarjetas y página de la campaña); usarlo también para leads, propuestas, etc. en vez de botones que dan vueltas.
- Marketing › Calendario: «Lo que sale» muestra todo el mes y se desliza dentro de su tarjeta, que a lo ancho mide lo mismo que el calendario. La línea de la izquierda une todos los puntos (también dos del mismo día y el cambio de día) y el realce al pasar el ratón ya no tapa la línea.
- Marketing › «Repaso del mes» pasa a «El mes por semanas»: cada semana con cuántas hay frente al ritmo de las marcas (cadencia), barra por estado, lo que falta y un botón «Planificar el …» en el primer día libre. Lo destacado (interacción, alcance, leads) sigue debajo. Las portadas en fila se quitaron (están en Feed).
- Campañas: sin la barra de color de la izquierda, una campaña sola en su fila ocupa la fila entera y el estado se elige en su menú.
- Marcas: sin la barra de color arriba de cada tarjeta. En la ficha, volver, logo y nombre arriba a la izquierda y las acciones a la derecha; Identidad y Estrategia miden lo mismo (sin hueco negro debajo de la más corta).

- Negocio › Mi negocio: las tarjetas de cada fila miden lo mismo (sin zona negra debajo de Tasas ni de Apariencia). La tarjeta de la tasa enseña conversiones rápidas (10, 50, 100 y 500 USD a bolívares con la tasa del día).
- Negocio › Conexiones: las tarjetas de una fila miden lo mismo. La web dice si los enlaces públicos responden, explica la caída cuando no y tiene «Abrir la web»; Claude cuenta lo que cargó este mes; API y Meta enseñan lo que harán como lista.
- «Listo» sale una sola vez: personalizando, el botón de arriba desaparece y queda el de la barra de ayuda (Inicio, Marketing y Portal).
- Portal: «Personalizar» va a la derecha de las pestañas (sin línea propia encima del tablero) y los filtros de Conversaciones (Todas, Sin leer) con «Escribir a un portal» también, junto a «Conectado».

- Dos piezas nuevas en `shared.rs`: `mini_stats` (la tira de mini widgets bajo el título) y `tabs_row` (las pestañas con sus controles a la derecha en la misma fila; en estrecho bajan). Usarlas en las demás pantallas con pestañas y filtros.
- Ventas › Leads: en Embudo y Lista, los mini widgets de Análisis bajo el título (nuevos y ganados del mes contra el mes pasado, conversión y valor del embudo). Etapa, Fuente, «Quitar filtros» y el buscador van a la derecha de las pestañas, y filtran también el Embudo. El contador sale en el subtítulo («12 leads… · se ven 3 de 12» al filtrar), sin línea propia. Análisis queda igual.
- Propuestas, Cotizaciones y Facturas: las pestañas de estado con Moneda, Orden, Columnas y el buscador en la misma fila. Los menús de la derecha se abren hacia la izquierda.
- Catálogo, ampliado: mini widgets (servicios, el más pedido, facturado este año con el catálogo, los que llevan 90 días sin salir); pestañas Todos / En uso / Sin usar, Orden (nombre, precio, más usados, usados hace poco) y buscador en una fila. Cada tarjeta dice en cuántos documentos sale y cuándo fue la última vez, lo facturado este año y, si la última vez se cobró otro precio, cuál. Botones «Facturar» y «Cotizar» (abren el documento con el servicio ya puesto) y Editar, Duplicar y Quitar. El uso se calcula buscando el nombre del servicio en las líneas de los documentos emitidos (sin acentos ni mayúsculas): si se cambia el nombre en una factura, no cuenta.

- Negocio: las pestañas (Perfil, Identidad de marca, Facturación, Conexiones, Escritorio) pasan a la píldora deslizante como el resto de la app; en estrecho se deslizan de lado.

Probar en Windows: que Alt+2 escribe @ en cualquier campo; que Marketing › Tablero y Leads › Embudo se deslizan con la rueda (con Shift) y el touchpad, con sombra a los lados; «Copiar ▾» en Horas y en Cobros, y el aviso al copiar; las píldoras de Calendario/Copys y de Gastos; la tabla de Gastos (marcar, abrir, el clip del recibo). En «Personalizar» de Inicio, Marketing y Portal: cambiar el tamaño con la píldora y con el tirador del borde derecho, arrastrar un widget a otro sitio y a un hueco de puntos, y mover la rueda encima de un widget (la página debe bajar). Fuera de «Personalizar»: que ninguna fila deje zona negra y que Cifras, Horas y Entradas llenen el alto de su vecino. Marketing: deslizar «Lo que sale» con la rueda, la línea uniendo los puntos, «Planificar el …» en una semana a la que le falta, el menú de estado en una tarjeta de campaña y en su página, y la ficha de una marca a distintos anchos. Negocio: Mi negocio y Conexiones sin huecos negros a distintos anchos, «Abrir la web». Portal: «Personalizar» y los filtros del chat en la fila de pestañas, y un solo «Listo» al personalizar. Ventas: la fila de pestañas con filtros y buscador en Leads, Propuestas, Cotizaciones, Facturas y Catálogo a lo ancho y en estrecho; que los menús de Orden y Etapa caben en la ventana; «Facturar» desde una tarjeta del Catálogo.
