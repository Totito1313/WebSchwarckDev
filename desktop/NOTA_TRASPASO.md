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

- **Negocio › Copia de seguridad.** Reglas en `schwarck_core::backup` (formato de archivo igual al de la web), pantalla en `copia_view.rs` (`CopiaUi` en `app.copia`). Las copias viven en `<carpeta de datos>/backups/` (junto a `schwarck_v2.db`), no en el servidor: el escritorio no tiene la sesión del panel web que piden `/api/admin/crm/backups`. `copia_view::startup` hace la automática del día y la de la carpeta en un hilo al abrir la app. Restaurar pide confirmación con el aviso de borrar (`__bk_restore__`, botón «Restaurar»). La carpeta elegida se guarda en `sync_meta` (es de este ordenador).
- **Negocio › Formas de cobro.** Pantalla y `PayForm` en `formas_view.rs` (`FormasUi` en `app.formas`, `ModalKind::PayEdit`). `open_modal(ModalKind::NewPayTemplate)` ahora abre `pay_open(None)`, así el editor de documentos (que pone `after_form = PayTemplate`) usa la misma ventana; `pay_submit` toma `after_form` y llama a `ed_after_pay_template`. El envío antiguo de `NewPayTemplate` en `main.rs` y su formulario en `forms.rs` quedaron sin uso (se pueden borrar). Las formas viejas que solo tenían `details` lo muestran como un dato «Detalle» al editarlas.
- **Negocio › Biblioteca.** Sección nueva `Section::Biblioteca`. Reglas en `negocio.rs` (`library`, `lib_filter`, `lib_move`, `lib_save_section`, `lib_save_block`, `lib_duplicate`, `lib_remove`, `lib_uses`), pantalla y ventanas en `biblioteca_view.rs` (`BibliotecaUi` en `app.lib`, `ModalKind::LibEdit` dibujada con `portal_view::dialog_shell`). Los campos de la ventana se crean al abrirla y se leen al pulsar «Guardar». Quitar pasa por `lib_confirmed` (`__lib_section__`, `__lib_block__`).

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
- Mi negocio: las otras versiones del logo y los documentos de marca se suben en el panel web (aquí se ven, se abren y se quitan; quitar no borra el archivo del almacén web). El color se cambia con su código o con los 12 de la marca, sin la zona de color libre. La tarifa por hora y el porcentaje van con botones − y +, sin escribir el número. Las fuentes del selector se ven todas en Inter. Comprobar en Windows que el logo (PNG, JPG, WebP o SVG) se ve en la ficha y en la muestra.

## Siguiente

El Portal de clientes y toda la zona Negocio (Mi negocio, Formas de cobro, Biblioteca y Copia de seguridad) están completos salvo lo de arriba. Todas las pantallas de Ventas, Trabajo, Dinero, Crecer y Negocio tienen ya su parte 1:1 en `PLAN_IMPLANTACION.md` §6. Falta comparar Inicio (`src/ui/negocio/screens/Inicio.jsx`) con la pantalla de inicio del escritorio, que es lo siguiente.
