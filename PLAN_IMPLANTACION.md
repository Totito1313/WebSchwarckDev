# Plan de Implantación, Arquitectura y Memoria de Cambios — Schwarck Platform v2

> **Propósito de este documento:** Memoria técnica viva y archivero de decisiones, migraciones y entregas del ecosistema Schwarck. Toda fase ejecutada debe quedar registrada en la **Sección 6 (Registro de Implantación y Cambios)** con fecha, archivos clave, verificación y commit.

---

## 1. Decisión Arquitectónica Principal (ADR-001)

- **Estado:** Aprobado (2026-12-04) · Línea base previa: `cd78ab5` (`B1–B3`, `C2–C4`, `F1`, `F2` completados).
- **Decisión:** Consolidar **Supabase (Postgres + Auth + Storage + Realtime + Edge Functions)** como **única base de datos principal** para Negocio y Portales, congelar el mantenimiento del panel web administrativo (`/admin/negocio/`), y evolucionar únicamente sobre **dos clientes nativos Offline-First** basados en **SQLite (WAL)**:
  1. **Android / iOS (Expo 58 + React Native + `expo-sqlite`)** — app móvil actual.
  2. **Windows Nativo (Rust + GPUI + `rusqlite` + Typst · 0 % Chromium)** — nueva app de escritorio en GPU que sustituye a `/admin/negocio/`.

### Política de Superficie Web (Congelamiento Controlado)

| Ruta / Componente Web | Estado | Responsabilidad |
|---|---|---|
| `/admin/negocio/` y `/admin/` | **Congelado (deprecated)** | Sin nuevas features. Se mantiene como respaldo hasta validar MVP Windows (Fase 3B). |
| `worker/index.js` (`/api/admin/crm/*`) | **Solo-lectura 30 días tras corte → Retiro** | Red de seguridad temporal tras migrar datos de KV a Supabase. |
| `/documento/#token` (`src/documento.js`) | **Activo (mínimo)** | Ventanilla pública para que clientes vean/firmen cotizaciones, propuestas y facturas desde WhatsApp sin instalar app, conectada directo a la Edge Function `public-doc` de Supabase. |
| `/cliente-nuevo/` | **Congelado estable** | Portal web de respaldo para clientes en PC/iOS sobre las mismas tablas `portal_*`. |
| Landing (`/`, `/cerofiao/`, `/apps/`) | **Sin cambios** | Sitio público estático en Cloudflare Pages. |

---

## 2. Contratos de Ingeniería (Inmutables en Ambas Plataformas)

### 2.1 Contrato Postgres (`supabase-postgres-best-practices`)
1. **Primary keys ordenadas por tiempo:**
   - Tablas `crm_*` conservan `id text primary key` (formato time-ordered `m<base36_ts><rand>` o ULID, compatible con `CRM_ID`), evitando remapear IDs históricos ni romper vínculos con `portal_clients.crm_customer_id`, `portal_projects.crm_project_id`, `portal_documents.crm_doc_id` o enlaces `[[página]]`.
   - Tablas `portal_*` mantienen sus `uuid primary key`.
2. **Cursor autoritativo del servidor:**
   - Todas las tablas sincronizables incluyen `server_updated_at timestamptz not null default now()` (fijado por trigger `BEFORE INSERT OR UPDATE` usando `clock_timestamp()`). Ningún cliente confía en su reloj local para calcular deltas.
3. **Soft Delete / Tombstones:**
   - Columna `deleted_at timestamptz` en tablas sincronizables. El borrado marca `deleted_at = now()` para propagar bajas a clientes offline. Purga diferida (> 90 días) por mantenimiento.
4. **RLS optimizada (`InitPlan`):**
   - Todas las tablas `crm_*` usan `using ((select private.is_admin())) with check ((select private.is_admin()))` para evaluación única por consulta.
5. **Índices de sincronización y consulta:**
   - Índice compuesto `(server_updated_at, id)` para paginación *keyset* sin `OFFSET`.
   - Índices parciales `WHERE deleted_at IS NULL` en claves foráneas activas (`customer_id`, `project_id`, `doc_id`, `status`).
6. **Datos mutables vs. eventos append-only:**
   - Fichas editables (`crm_customers`, `crm_projects`, `crm_tasks`, `crm_leads`, `crm_pages`, cabecera de `crm_docs`): *Last-Write-Wins* con bloqueo en servidor para documentos firmados.
   - Eventos críticos (`crm_doc_payments`, `crm_time_entries`, `crm_doc_events`, `portal_comments`, `portal_submissions`): **append-only por fila**, evitando sobrescrituras entre dispositivos offline.
7. **Numeración correlativa atómica (`FAC`, `COT`, `PRO`, `REC`):**
   - Todo borrador offline nace con `number = ''` y `status = 'draft'`. Al emitir online, `private.crm_next_doc_number(doc_type, issue_year)` bloquea `crm_sequences` (`FOR UPDATE`) y asigna un correlativo único irrepetible.

### 2.2 Contrato Offline-First Común (Android `expo-sqlite` ↔ Windows `rusqlite`)
- **Lectura:** La UI lee exclusivamente desde SQLite local en modo WAL (arranque instantáneo, 0 pantallas en blanco).
- **Escritura:** Mutación local en SQLite + registro en `_outbox` dentro de la misma transacción.
- **Adjuntos:** Cola `_media_outbox` que persiste binarios localmente hasta subirlos a Storage (`portal` o `negocio`), reemplazando la ruta local por `storage_path` antes de despachar la fila (nunca `file://` en Postgres).
- **Sincronización:** `Push _media_outbox` → `Push _outbox` (idempotente vía RPC `crm_sync_push` / upserts) → `Pull delta` (`WHERE server_updated_at > cursor` vía RPC `crm_sync_pull`) disparado al abrir, reconectar o recibir ping de Supabase Realtime.
- **Paridad de dominio TS ↔ Rust:** Suite de pruebas canónicas en `shared/domain-fixtures/` validada tanto por Node/TS (`scripts/verify-domain-fixtures.mjs`) como por `cargo test` en Rust con tolerancia `0.00`.

---

## 3. Estructura Objetivo del Repositorio

```text
WebSchwarckDev/
├── PLAN_IMPLANTACION.md                        # Este archivo (memoria viva y archivero)
├── shared/
│   ├── sync-contract.json                      # Contrato de tablas, columnas sync y versión
│   └── domain-fixtures/                        # Fixtures JSON canónicos (TS + Rust)
├── scripts/
│   ├── verify-domain-fixtures.mjs              # Verificador de fixtures en Node/TS
│   └── migrate-kv-to-supabase.mjs              # Migración idempotente KV -> Postgres + Storage
├── supabase/
│   ├── migrations/
│   │   ├── ... (migraciones portal existentes)
│   │   └── 20261205120000_crm_unified_core.sql # Tablas crm_*, sync columns, RLS, RPCs, triggers, Storage
│   └── functions/
│       ├── portal/
│       ├── portal-mcp/
│       └── public-doc/                         # Endpoint público /documento/#token sobre Supabase
├── mobile/                                     # Android/iOS (Expo 58 + expo-sqlite)
│   └── src/lib/sync/                           # Motor SQLite WAL + Outbox + Media Outbox
├── desktop/                                    # Windows Nativo (Rust Cargo Workspace, 0 % Chromium)
│   ├── Cargo.toml
│   └── crates/
│       ├── schwarck-core/                      # SQLite WAL, Sync Engine, Dominio, Auth
│       ├── schwarck-ui/                        # Biblioteca completa HeroUI Schwarck + Motor de Animaciones 120 FPS (GPUI)
│       ├── schwarck-pdf/                       # Motor PDF vectorial (pdf-writer 0.15)
│       └── schwarck-desktop/                   # Réplica completa /admin/negocio/ en GPU nativa (GPUI + gpui-component)
└── src/ & worker/                              # Panel web congelado (solo /documento/ activo)
```

---

## 4. Hoja de Ruta por Fases y Estado

| Fase | Nombre | Alcance principal | Estado |
|---|---|---|---|
| **Fase 0** | **Preparación, Contratos y Freeze** | `PLAN_IMPLANTACION.md`, `shared/sync-contract.json`, `shared/domain-fixtures/`, verificador TS, freeze documental de `/admin/negocio/` | **Completado** *(28/28 fixtures OK)* |
| **Fase 1** | **Supabase como BD Principal (`F10`)** | Migración SQL `crm_*` + sync columns en `portal_*`, RLS, RPCs `crm_sync_pull`/`crm_sync_push`, triggers puente, Storage `negocio`, Edge Function `public-doc`, reconexión `/documento/`, script migración KV → Supabase | **Completado** *(en vivo en `zblcnysojrogwbflived` + `public-doc` ACTIVE)* |
| **Fase 2** | **Offline-First SQLite en Android (`F8`)** | `expo-sqlite` WAL, `mobile/src/lib/sync/` (`_outbox`, `_media_outbox`, `engine`), migración `negocio-store` a Supabase (adiós doble login/KV) y `portal-store` offline real | **Completado** *(APK release 109.94 MB firmado)* |
| **Fase 3A** | **Windows Rust: Spike GPUI + `schwarck-core`** | Instalar `rustup`/MSVC, Cargo workspace (`schwarck-core`, `schwarck-pdf`, `schwarck-desktop`), SQLite WAL + sync + fixtures 100 % verdes + validación GPU/RAM (< 80 MB) | **Completado** *(19.14 MB · 46.41 MB RAM privada · 28/28 fixtures)* |
| **Fase 3B** | **Windows Rust: MVP Operativo Diario** | Shell Linear (`Ctrl+K`, bandeja Windows + cronómetro), Resumen, Clientes, Leads + `F1`, Proyectos/Tareas/`billWork`, Horas, Gastos | **Completado** *(23.47 MB · 30.49 MB RAM privada · 0 warnings)* |
| **Fase 3C** | **Windows Rust: Motor Documental Vectorial PDF** | `schwarck-pdf` sobre `pdf-writer 0.15` (Facturas, Cotizaciones, Propuestas, Recibos PDF < 5 ms), cobros append-only, enlaces `/documento/#token` y vista Documentos | **Completado** *(PDF < 1 ms · 0 warnings)* |
| **Fase 3D** | **Windows Rust: Módulos Secundarios y Empaquetado** | Marketing, Páginas, Ajustes/Backups JSON, subsistema GUI sin consola y empaquetado portátil `Schwarck-Desktop.exe` | **Completado** *(23.86 MB · `Schwarck-Desktop.exe` en Escritorio)* |
| **Fase 4** | **Cápsulas de Features Futuras** | Despliegue escalonado por contrato SQL + Android + Windows: **`F3`**, **`F4`**, **`F5`**, **`F7` (Completados)**, `F9`, `C1*` *(requiere `google-services.json`)*, `F6` en banca | **En progreso** *(`F3`, `F4`, `F5` y `F7` listos)* |

---

## 5. Encapsulación de Features Futuras (Fase 4)

Cada cápsula sigue el mismo ciclo: **1. Migración SQL + RLS → 2. Contrato Sync + Fixtures → 3. Plataforma 1ª → 4. Plataforma 2ª**.

| Orden | Cápsula | Contrato de Datos | 1ª Plataforma | 2ª Plataforma |
|---|---|---|---|---|
| 1 | **`F3` — Centro de Notificaciones + Turno** | `studio_notifications` + `quiet_hours` en `prefs`/`crm_settings` | Android | Windows (Native Toasts) |
| 2 | **`F4` — Portal Financiero & Recordatorios (USD/VES)** | Vista `crm_customer_statement` + `crm_payment_reminders` + tasa BCV | Windows (PDF Typst) | Android (WhatsApp 1-toque) |
| 3 | **`F5` — Chat v3 (Voz, Reply, FTS5, Msg → Tarea)** | `reply_to_id`, `audio_path`, `duration_ms` + índice FTS5 SQLite | Android | Windows |
| 4 | **`C1*` — Push Nativas Android (FCM) + Live** | `provider` en `portal_push` + FCM v1 *(requiere `google-services.json`)* | Android | Windows *(cubierto en F3)* |
| 5 | **`F7` — Revisión Visual Anotada (Markup)** | `portal_content_annotations` (`asset_idx`, `x`, `y`, `timestamp_ms`) | Android | Windows |
| 6 | **`F9` — Widgets Android + Accesos Rápidos** | Lectura directa SQLite Android + App Shortcuts | Android | Windows *(System Tray en 3B)* |
| — | ~~`F6` — Asistente IA / OCR~~ | Edge Function aislada | *En banca* | — |

---

## 6. Registro de Implantación y Cambios (Archivero Vivo)

> Cada bloque implementado se añade aquí en orden cronológico inverso con su commit, archivos creados/modificados y verificación ejecutada.

| Fecha | Fase | Cambio / Entregable | Archivos clave | Verificación | Commit |
|---|---|---|---|---|---|
| 2026-12-06 | **Pulido `Inicio` 1:1: Isla flotante translúcida real, Drag-and-Drop Bento 12 col, 15 widgets, hover nativo y `SplitButton` sin recorte** | **Isla flotante real:** `main-scroll` ocupa `100%` (`pt: 80px`, `max-w: 1640px`) para que el contenido pase visiblemente por detrás del cristal translúcido `sw-glass` (`block_mouse_except_scroll`) sin franja negra; **`SplitButton` y `ButtonGroup`:** bordes exteriores redondeados preservados en `hover`/`active` (`group_segment_left`/`group_segment_right`); **Tablero `Inicio` Bento nativo:** CSS Grid real de 12 columnas (`S=4`, `M=6`, `L=8`, `XL=12`), **Drag-and-Drop nativo GPUI** (`on_drag` + `WidgetDragPreview` + `drag_over` + `on_drop`), lienzo de matriz de puntos (`dot_grid_backdrop`) y huecos punteados interactivos en espacios vacíos; **barra de edición flotante compacta** (`BtnSize::Xs` + `toggle_group_item_compact` + `Grip`) que nunca desborda en tarjetas `S`; **los 15 widgets oficiales** (añadidos `Horas de la semana`, `Para hoy`, `Próximos días`, `Documentos recientes` y `Notas` persistida + `WidgetGallery` scrollable con insignias `S/M/L/XL`); **`Accesos directos`** 1:1 con CSS Grid 2/3/6, 20 accesos y `ShortcutPicker` integrado en modo personalizar; **interacciones `hover` reales** (`on_hover`) en columnas de `Entradas y salidas` (globo flotante sin desplazamiento + línea recta sin sobreimpulso), `Horas de la semana`, `En qué se fue` (`Stack`/`Side`), KPIs clicables y filas de widgets | `desktop/crates/schwarck-ui/src/{tokens,buttons,charts,components}.rs`, `desktop/crates/schwarck-core/src/models.rs`, `desktop/crates/schwarck-desktop/src/{main,views,doc_editor,catalog_view}.rs` | `cargo check --workspace` (0 warnings), `cargo test` (19/19 OK: 6 core + 2 pdf + 11 ui), auditoría 0 emojis OK, GUI smoke-test OK (`Responding=True`, `34.82 MB` RAM privada), `Schwarck-Desktop.exe` (32.62 MB) | *Este commit* |
| 2026-12-06 | **Fases P1–P3 HeroUI Pro: Gráficos interactivos, DataGrid + ActionBar, Inicio personalizable, DocEditor hoja, Drawer, Select, Calendar y AlertDialog** | **93 iconos SVG** oficiales `@gravity-ui/icons` embebidos (**0 emojis**); **P1:** gráficos vectoriales interactivos (`composed_chart_interactive` con banda de columna activa, línea guía vertical, punto resaltado y Tooltip flotante `bg-overlay`; `donut_chart_interactive` con foco por sector y desglose central), `DataGrid` Pro con cabeceras ordenables (`SortDir`) y selección múltiple + `Floating ActionBar` inferior animada GPU; **P2:** tablero `Inicio` personalizable (`Personalizar` + barra glass + 10 widgets en vivo + redimensión `S/M/L/XL`/reordenar/ocultar + modal `WidgetGallery` persistido en SQLite `ui:home_layout:v1`) y `DocEditor` hoja visual de papel (`doc_editor.rs`: barra sticky `sw-glass`, selector `USD/VES`, selector de cliente, duplicar/convertir a factura/cambiar estado, partidas interactivas e inspector lateral deslizante `Catálogo \| Pagos \| Compartir`); **P3:** `Select` + `ListBox`, `DatePicker` + `Calendar` gregoriano interactivo, `Drawer` lateral deslizable (fichas de Clientes y Leads) y confirmación destructiva `AlertDialog` en todos los borrados; todo demostrado en vivo dentro del **Catálogo UI** (Configuración › Mi negocio / Cuenta) | `desktop/crates/schwarck-ui/{assets/icons/*.svg,src/{lib,icons,motion,charts,datagrid,pickers}.rs}`, `desktop/crates/schwarck-core/src/models.rs`, `desktop/crates/schwarck-desktop/src/{main,views,doc_editor,catalog_view}.rs` | `cargo check --workspace` (0 warnings), `cargo test` (19/19 OK: 6 core + 2 pdf + 11 ui incl. 93 SVGs y calendario gregoriano), auditoría 0 emojis OK, GUI smoke-test OK (`Responding=True`, `36.05 MB` RAM privada), `Schwarck-Desktop.exe` (31.96 MB) | `944733f` |
| 2026-12-05 | **Paridad HeroUI v3: Iconos SVG `@gravity-ui/icons`, `Switch` 1.375:1, Tabs deslizantes, Cross-Fade, Dropdowns y Gráficos Vectoriales GPU** | 88 iconos SVG vectoriales oficiales `@gravity-ui/icons` embebidos en `schwarck-ui` (**0 emojis** en toda la app); `Switch` exacto de HeroUI v3 (riel 2:1, perilla rectangular `1.375:1`, deslizamiento fluido 120 FPS `--ease-out-fluid` e iconos interactivos en perilla y riel); `Tabs` y `Segment` con indicador deslizante real medido por GPU (`on_children_prepainted`) en Isla, `AreaTabs` y sub-pestañas; transición Cross-Fade rápida y suave (fade-out 110ms + fade-in 170ms) entre pantallas; botón multifunción `SplitButton` + `Dropdown.Popover`, `AlertsPopover` con `BadgeAnchor`, `Account` Popover (`ThemeSwitch` + Catálogo UI) y reubicación del **Catálogo de componentes** dentro de Configuración (`Mi negocio` / `Cuenta`) sacándolo de las pestañas principales; biblioteca ampliada (`Checkbox`, `Radio`, `Slider`, `NumberStepper`, `Tag`, `ColorSwatch`, `Alert`, `Card` 4 variantes, `Accordion`, `Breadcrumbs`, `Pagination`, `AvatarGroup`, `Skeleton`, `Loader`, `Stepper`, `Timeline`); gráficos vectoriales nativos GPU (`gpui::canvas` + `PathBuilder` + `linear_gradient`): `Sparkline` de línea en KPIs, `ComposedChart` (Barras + Área + Línea + modo tabla), `Area/Line` de tendencia en Cobros/Gastos, `DonutChart` circular y `ProgressCircle` | `desktop/crates/schwarck-ui/{assets/icons/*.svg,src/{lib,icons,tokens,motion,buttons,controls,tabs,charts,overlays,components}.rs}`, `desktop/crates/schwarck-desktop/src/{main,views,catalog_view}.rs` | `cargo check --workspace` (0 warnings), `cargo test` (18/18 OK: 6 core + 2 pdf + 10 ui incl. 88 SVGs, ratio Switch, Tabs deslizantes y charts), auditoría 0 emojis OK, GUI smoke-test OK (`Responding=True`, `35.73 MB` RAM privada), `Schwarck-Desktop.exe` (30.73 MB) | `51a586d` |
| 2026-12-05 | **Biblioteca `schwarck-ui` + Animaciones 120 FPS + Pantallas completas `/admin/negocio/`** | Nuevo crate reutilizable `schwarck-ui` transcribiendo la biblioteca HeroUI completa (`BtnVariant` Primary/Secondary/Tertiary/Soft/Outline/Ghost/Danger/DangerSoft, `BtnSize` Sm/Md/Lg, `disabled`/`pending`, `ButtonGroup`, `IconButton`, `CloseButton`, `ToggleButton`, `SwitchField`, `TrendChip`, `KpiGroup` con sparklines, `ComposedChart` y `ProgressMeter` animados GPU, `KanbanColumn`, `Empty`, `ToastBanner` flotante y verificación WCAG 2.1); motor de animaciones 120 FPS (`animate_screen_enter`, `animate_modal_enter`, `animate_toast_enter`, `animate_bar_height`, `animate_meter_width`, `animate_live_dot`); cronómetro vivo tickeando cada 1 s; pantallas completas de `/admin/negocio/` incluyendo **Catálogo de servicios**, **Formas de cobro**, **Editor inline de documentos con inyección de catálogo**, **Kanban Leads/Tareas**, **Detalle inline de cliente USD/VES**, **Cobros 12m + Aging**, y **Catálogo UI** interactivo en vivo (`Negocio › Catálogo UI`) | `desktop/Cargo.toml`, `desktop/crates/schwarck-ui/{Cargo.toml,src/{lib,tokens,motion,buttons,components}.rs}`, `desktop/crates/schwarck-core/src/models.rs`, `desktop/crates/schwarck-desktop/{Cargo.toml,src/{main,views,catalog_view}.rs}`, `desktop/scripts/package-windows.ps1` | `cargo check --workspace` (0 warnings), `cargo test` (13/13 OK: 6 core + 2 pdf + 5 ui WCAG/easing/buttons), GUI smoke-test OK (`Responding=True`, `37.41 MB` RAM privada), `Schwarck-Desktop.exe` (30.02 MB) | `b796080` |
| 2026-12-05 | **Reinicio BD + Rediseño HeroUI** | Limpieza total de tablas `public.*` en Supabase (`0` filas, `auth.users` preservado) y SQLite local listos para el 11 de diciembre; rediseño completo de `schwarck-desktop` replicando `/admin/negocio/` (HeroUI Schwarck): isla flotante superior con 6 zonas (`Inicio`, `Ventas`, `Trabajo`, `Dinero`, `Crecer`, `Negocio`), `AreaTabs`, `Widget` de doble marco `28px`/`22px`, `KpiGroup`, tema Claro/Oscuro AMOLED, estados `Empty` sin datos demo y modales nativos con `Input` + Login Supabase persistido | `desktop/crates/schwarck-core/src/sync.rs`, `desktop/crates/schwarck-desktop/src/{theme,views,main}.rs` | `cargo check` (0 warnings), `cargo test` (8/8 OK), smoke-test GUI OK, `Schwarck-Desktop.exe` (29.37 MB) | `1e2e457` |
| 2026-12-05 | **Despliegue Supabase** | Activación en vivo sobre `SchwarckDevWeb` (`zblcnysojrogwbflived`): aplicadas las 5 migraciones SQL (`crm_unified_core`, `F3`, `F4`, `F5`, `F7`), desplegada Edge Function `public-doc` (v1, `ACTIVE`, `verify_jwt: false`) y sincronizados los ajustes de trigger/vista en repo | `supabase/migrations/20261205150000_f3_notifications_quiet_hours.sql`, `20261205160000_f4_financial_statements_reminders.sql`, `20261205180000_f7_visual_markup_annotations.sql`, `PLAN_IMPLANTACION.md` | SQL check (22 `crm_*`, 3 RPCs, bucket `negocio`, `public-doc` ACTIVE) + Security Advisors (0 ERROR) | `461e3de` |
| 2026-12-05 | **Fase 4 — F7** | Cápsula `F7` (Revisión Visual Anotada — Markup): migración SQL `portal_content_annotations` (`x`, `y` normalizados `0..1`, `timestamp_ms`, RLS InitPlan + Realtime), motor `markup.rs` en `schwarck-core`, tipo `PortalContentAnnotation` en Android y vista **Revisión (`R`)** con lienzo GPU de pines interactivos en `schwarck-desktop` | `supabase/migrations/20261205180000_f7_visual_markup_annotations.sql`, `shared/sync-contract.json`, `mobile/src/lib/types.ts`, `desktop/crates/schwarck-core/src/{lib,markup}.rs`, `desktop/crates/schwarck-desktop/src/{views,main}.rs` | `test:fixtures` (28/28), `mobile tsc` (0), `cargo test` (8/8 OK), `cargo check` (0 warnings), `Schwarck-Desktop.exe` (24.19 MB) | `50f94a4` |
| 2026-12-05 | **Fase 4 — F5** | Cápsula `F5` (Chat v3 — Voz, Reply, búsqueda FTS5 en SQLite y Mensaje → Tarea): migración SQL (`reply_to_id`, `audio_path`, `duration_ms`, `converted_task_id` + índice GIN FTS en español sobre `portal_comments`), tablas `chat_messages` + `chat_messages_fts` (`USING fts5`) en Android y Rust, motor `chat.rs` y vista **Chat v3 (`C`)** en `schwarck-desktop` | `supabase/migrations/20261205170000_f5_chat_v3_fts_voice_reply.sql`, `mobile/src/lib/sync/db.ts`, `desktop/crates/schwarck-core/src/{lib,db,chat}.rs`, `desktop/crates/schwarck-desktop/src/{views,main}.rs` | `test:fixtures` (28/28), `mobile tsc` (0), `cargo test` (7/7 OK), `cargo check` (0 warnings), `Schwarck-Desktop.exe` (24.10 MB) | `8cb0293` |
| 2026-12-05 | **Fase 4 — F4** | Cápsula `F4` (Portal Financiero & Recordatorios USD / VES): migración SQL (`crm_payment_reminders`, vista `crm_customer_statement` con `security_invoker`, `bcv_rate` en `crm_settings`), Estado de Cuenta PDF vectorial USD/VES en `schwarck-pdf`, botones **Estado PDF** y **WhatsApp USD/VES** en `schwarck-desktop` y paridad `buildReminderWhatsAppUrl` en Android | `supabase/migrations/20261205160000_f4_financial_statements_reminders.sql`, `shared/sync-contract.json`, `desktop/crates/schwarck-core/src/models.rs`, `desktop/crates/schwarck-pdf/src/lib.rs`, `desktop/crates/schwarck-desktop/src/{views,main}.rs`, `mobile/src/lib/negocio-calc.ts` | `test:fixtures` (28/28), `mobile tsc` (0), `cargo test` (6/6 OK), `cargo check` (0 warnings), `Schwarck-Desktop.exe` (24.03 MB) | `9fe46a7` |
| 2026-12-05 | **Fase 4 — F3** | Cápsula `F3` (Centro de Notificaciones Unificado + Modo Turno / No Molestar): migración SQL `studio_notifications` + `crm_settings.quiet_hours` (RLS InitPlan + Realtime), actualización `sync-contract.json`, motor `notifications.rs` en `schwarck-core` (paridad 1:1 con Android) y vista **Bandeja (`B`)** + presets Turno/Pausa 1h en `schwarck-desktop` | `supabase/migrations/20261205150000_f3_notifications_quiet_hours.sql`, `shared/sync-contract.json`, `desktop/crates/schwarck-core/src/{lib,notifications}.rs`, `desktop/crates/schwarck-desktop/{Cargo.toml,src/{views,main}.rs}` | `npm run test:fixtures` (28/28), `cargo test` (5/5 OK), `cargo check --workspace` (0 warnings), `Schwarck-Desktop.exe` (23.98 MB) | `3ec6001` |
| 2026-12-05 | **Fase 3D** | Módulos secundarios (**Marketing `8`**, **Páginas `9`**, **Ajustes & Backups JSON `0`**), subsistema Windows GUI sin consola (`windows_subsystem = "windows"`) y script de empaquetado `package-windows.ps1` publicando `Schwarck-Desktop.exe` en Escritorio | `desktop/crates/schwarck-core/src/models.rs`, `desktop/crates/schwarck-desktop/src/{views,main}.rs`, `desktop/scripts/package-windows.ps1` | `cargo check --workspace` (0 warnings), `cargo test` (4/4 OK), `package-windows.ps1` → `Schwarck-Desktop.exe` (23.86 MB) | `d6e3954` |
| 2026-12-05 | **Fase 3C** | Motor Documental Vectorial PDF (`pdf-writer 0.15`, núcleo PDF de Typst) en `schwarck-pdf` con soporte WinAnsi español, tabla de ítems, IVA/retenciones, pagos y pie `/documento/#token`; `DocRecord`, cobros append-only (`crm_doc_payments`) y `crm_doc_shares` en `schwarck-core`; vista **Documentos (atajo `7`)** en `schwarck-desktop` con apertura nativa del PDF y copia al portapapeles | `desktop/Cargo.toml`, `desktop/crates/schwarck-core/src/models.rs`, `desktop/crates/schwarck-pdf/{Cargo.toml,src/lib.rs}`, `desktop/crates/schwarck-desktop/src/{views,main}.rs` | `cargo test -p schwarck-core -p schwarck-pdf` (4/4 OK · PDF < 1 ms), `cargo check --workspace` (0 warnings), `cargo build -p schwarck-desktop --release` OK | `46d5be8` |
| 2026-12-05 | **Fase 3B** | MVP Operativo Diario en Windows (Rust + GPUI): modelos tipados CRM (`Customer`, `Lead`, `Project`, `Task`, `TimeEntry`, `Expense`), conversión rápida de Leads (`F1`), `billWork`, semilla demo, shell Linear interactivo con atajos `1–6` y paleta `Ctrl+K`, cronómetro nativo, botón sync Supabase y las 6 vistas operativas sobre SQLite WAL | `desktop/crates/schwarck-core/src/{lib,models}.rs`, `desktop/crates/schwarck-desktop/src/{theme,views,main}.rs` | `cargo test -p schwarck-core` (3/3 OK), `cargo check --workspace` (0 warnings), `cargo build -p schwarck-desktop --release` (23.47 MB · 51.36 MB WorkingSet · 30.49 MB RAM privada) | `25bbf93` |
| 2026-12-05 | **Fase 3A** | Toolchain Rust `1.100.1` MSVC + workspace `desktop/` (`schwarck-core`, `schwarck-pdf`, `schwarck-desktop`); motor SQLite WAL (`rusqlite 0.43`), cliente sync Supabase (`reqwest`/`rustls`), dominio financiero con paridad 0.00 y spike nativo Windows GPU (`gpui-pre 0.3.15` + `gpui-component 0.12.0`, 0 % Chromium) | `desktop/Cargo.toml`, `desktop/crates/schwarck-core/src/{lib,finance,db,sync}.rs`, `desktop/crates/schwarck-pdf/src/lib.rs`, `desktop/crates/schwarck-desktop/src/main.rs`, `.gitignore` | `cargo test -p schwarck-core -p schwarck-pdf` (28/28 fixtures + SQLite OK), `cargo build -p schwarck-desktop --release` (0 warnings · 19.14 MB · 46.41 MB RAM privada) | `c4fab13` |
| 2026-12-04 | **Fase 2** | Motor Offline-First SQLite WAL (`expo-sqlite`) en Android: `db.ts`, `crm-sync.ts`, `portal-offline.ts`; migración de `negocio-store` a SQLite + RPCs Supabase (`crm_sync_pull`/`crm_sync_push` + Realtime, fallback KV automático); caché SQLite + cola `outbox`/`media_outbox` y banner pendiente (`F8`) en `portal-store` y 6 pantallas | `mobile/package.json`, `mobile/src/lib/sync/{db,crm-sync,portal-offline}.ts`, `mobile/src/lib/{negocio,portal}-store.tsx`, `mobile/src/components/PortalUI.tsx`, 6 pantallas con `OfflineBanner` | `tsc --noEmit` (0), `eslint .` (0 err / 0 warn), `gradlew assembleRelease` + `apksigner verify` OK | `d4cd24e` |
| 2026-12-04 | **Fase 1C** | Script idempotente de migración y cuadre financiero KV → Supabase (`--dry-run` / `--apply`) | `scripts/migrate-kv-to-supabase.mjs` | `node --check` OK | `aad3673` |
| 2026-12-04 | **Fase 1B** | Edge Function `public-doc` (PBKDF2, vistas, firma PNG en Storage, rechazo) + reconexión `/documento/` con fallback KV | `supabase/functions/public-doc/index.ts`, `src/documento.js` | `npm run build` + 14 hashes CSP OK | `aad3673` |
| 2026-12-04 | **Fase 1A** | Migración SQL unificada: 19 tablas `crm_*` + `crm_sequences`, `server_updated_at`/`deleted_at` en `crm_*` y `portal_*`, RLS InitPlan, `crm_next_doc_number`, `crm_sync_pull`, `crm_sync_push`, trigger puente a `portal_documents`, Realtime y bucket privado `negocio` | `supabase/migrations/20261205120000_crm_unified_core.sql` | Revisión `supabase-postgres-best-practices` | `aad3673` |
| 2026-12-04 | **Fase 0** | Memoria viva `PLAN_IMPLANTACION.md`, contrato de sync v2 y suite canónica de fixtures financieros TS/Rust | `PLAN_IMPLANTACION.md`, `shared/sync-contract.json`, `shared/domain-fixtures/finance.json`, `scripts/verify-domain-fixtures.mjs`, `package.json` | `npm run test:fixtures` (28/28 OK) | `aad3673` |
