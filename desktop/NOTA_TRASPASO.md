# Nota de traspaso (11 de diciembre de 2026)

Trabajo hecho desde una sesión en la nube (Linux), sin poder compilar el `.exe` ni abrir la ventana en Windows. Todo pasa `cargo check --workspace --all-targets --offline` (0 errores, 0 warnings) y `cargo test --workspace` en Linux. Al retomarlo en el PC conviene compilar en Windows y revisar a ojo lo de abajo.

## Commits

- `4f84ae0` — **Slider de zonas congelado.** La zona de arrastre de la ventana cubría toda la isla y se tragaba los clics. Ahora el logo y las zonas (izquierda) y los controles (derecha) se quedan su clic con `claim_island_clicks` en `main.rs`; el resto de la isla sigue arrastrando. Prueba: `island_click_tests`.
- `742cff4` — **Portal de clientes (Resumen y Portales).**
  - `schwarck-core/src/portal.rs`: la lógica pura (con 10 pruebas).
  - `schwarck-core/src/portal_io.rs`: la entrada con la cuenta del estudio y las llamadas a `portal_*`.
  - `schwarck-core/src/sync.rs`: `rest_select`, `rest_count`, `rest_insert`, `rest_update`, `rest_delete` y `auth_user`.
  - `schwarck-desktop/src/portal_view.rs`: la pantalla; se conecta en `go_section`, `close_floating_menus`, `confirm_delete_now` (`"__portal__"`) y tras «Entrar».

## Sin verificar

- Compilación en Windows y el `.exe`.
- El clic del slider en una ventana real (solo hay prueba de GPUI en Linux).
- El aspecto de la pantalla del Portal (tamaños, rejilla de tarjetas, menús que se salen del borde).
- Ninguna llamada real a Supabase: entrada como administrador, resumen, peticiones, «Sincronizar ahora», igualar datos, «Mandar al reporte», archivar y borrar. Revisar que los nombres de columnas coincidan con las migraciones `supabase/migrations/*portal*` si algo falla.

## Pendiente o simplificado respecto a la web

- Accesos, Identidad, «Nuevo portal», Permisos y «Conectar Claude» abren el panel web; falta portarlos (`PortalAdmin.jsx`).
- «Mandar al portal» es una lista para marcar dentro de la tarjeta, no un diálogo.
- Sin el QR «En el teléfono», sin logos de portal (salen las iniciales), sin «Desconectar» y sin el flujo «Crear cuenta» de la tarjeta de conexión.
- El botón «Crear» de la sección sigue siendo «Nuevo mensaje» (Chat v3).

## Siguiente

Portar `PortalAdmin.jsx` (Accesos, Identidad y los diálogos) y seguir con el resto del plan de paridad.
