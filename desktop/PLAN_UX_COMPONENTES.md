# Schwarck Desktop: auditoría de UX y plan de componentes

Dec 12, 2026 · @Sebastián Medina

Revisado sobre `main` hasta el commit `79294de` (12 de diciembre, 00:06 Caracas), carpeta `desktop/`. Reauditado en Windows sobre `7860b69` (que añadió `168bfe6` y `7860b69` en `main`) antes de iniciar la Fase 0.

## Sí se pueden hacer componentes como en Kotlin

Rust y GPUI permiten exactamente lo que describes: un componente que se escribe una vez, se llama en cualquier pantalla y cambia según sus atributos. No es una limitación del lenguaje; el problema está en cómo se usó.

En GPUI hay dos formas, que equivalen a las de Compose:

| Compose (Kotlin) | GPUI (Rust) | Para qué |
| --- | --- | --- |
| `@Composable fun StatusPill(status, onPick)` | `struct StatusPill` con `#[derive(IntoElement)]` e `impl RenderOnce` | Componentes sin estado propio: botón, píldora, tarjeta, fila, cabecera |
| Parámetros y `Modifier` | Métodos que devuelven `Self`: `.size(..)`, `.variant(..)`, `.on_pick(..)` | Atributos opcionales con valor por defecto |
| `remember` / ViewModel | `Entity<T>` con `impl Render` | Componentes con estado: tablero de widgets, menú abierto, buscador |

Así se vería un componente bien hecho y su uso en cualquier pantalla:

```rust
#[derive(IntoElement)]
pub struct StatusPill { id: ElementId, status: Status, on_pick: Option<Rc<dyn Fn(Status, &mut Window, &mut App)>> }

impl StatusPill {
    pub fn new(id: impl Into<ElementId>, status: Status) -> Self { Self { id: id.into(), status, on_pick: None } }
    pub fn on_pick(mut self, f: impl Fn(Status, &mut Window, &mut App) + 'static) -> Self { self.on_pick = Some(Rc::new(f)); self }
}

impl RenderOnce for StatusPill {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement { /* píldora + menú, siempre igual */ }
}

// En Campañas, Leads, Propuestas o Tareas:
.child(StatusPill::new("cmp-1", c.status).on_pick(move |s, w, cx| guardar(s)))
```

La propia librería `gpui-component`, que ya está en el proyecto, está hecha así (`Button::new("id").label(..).on_click(..)`).

### Por qué hoy se rompe la coherencia

El proyecto ya tiene su librería, `schwarck-ui`, con 228 piezas públicas en 16 módulos. Fallan tres cosas:

1. **Las piezas son funciones que devuelven un `div` suelto.** `hero_card(variant, p)` devuelve un `Div` y cada pantalla le encadena su propio relleno, radio y disposición (`hero_card(..).flex_row().items_start()…`). Cada llamada termina siendo una variante distinta.
2. **Muchas pantallas no las usan.** Se tradujo el JSX de la web línea a línea con `div()` a mano: hay 3.080 `div()` y 3.518 medidas en píxeles escritas a mano solo en `schwarck-desktop`.
3. **No hay tokens de espaciado, radio ni tamaño de letra.** `tokens.rs` tiene colores, pero no espacios ni radios. Por eso hay 10 radios distintos (16, 12, 24, 8, 20, 14, 10, 6, 28, 22 px) y 45 colores escritos a mano.

La solución no es reescribir la app: es convertir las piezas que más se repiten en componentes con atributos cerrados (sin estilos encadenados desde fuera), poner tokens y migrar pantalla por pantalla.

## Qué se reutiliza hoy y qué se dibuja a mano

La app tiene unas 83.000 líneas en cuatro crates: `schwarck-core` (reglas y datos), `schwarck-pdf`, `schwarck-ui` (el kit) y `schwarck-desktop` (las pantallas). Las pantallas usan el kit para lo básico, pero cada zona repite a mano lo intermedio: tableros, menús, steppers, tarjetas y filas de filtros.

### Lo que sí se comparte bien

| Pieza | Dónde vive | Usos en pantallas |
| --- | --- | --- |
| Botones `hero_button*`, `icon_button` | `schwarck-ui/src/buttons.rs` | \~370 |
| Iconos `IconName` | `schwarck-ui/src/icons.rs` | 1.200 |
| `page_header` | `schwarck-ui/src/components.rs` | 20 |
| `empty_state` | `components.rs` | 46 |
| `widget_pro` (tarjeta de widget) | `components.rs` | 70 |
| `data_grid_shell` (tabla) | `schwarck-ui/src/datagrid.rs` | 8 (Clientes, Documentos, Tareas, Gastos, Cobros, Leads) |
| `scroll_shadow` | `schwarck-ui/src/feedback.rs` | 26 |
| Piezas de «Personalizar» (`edit_pill`, `resize_handle`, `drag_preview`, `dot_gap`) | `schwarck-desktop/src/widget_grid.rs` | Inicio, Marketing y Portal |

### Lo que cada pantalla dibuja por su cuenta

| Patrón | Implementaciones | Archivos |
| --- | --- | --- |
| Motor de widgets | 2 motores con 2 catálogos y 2 formas de guardar | Inicio: `views.rs` (`WidgetMeta`, guarda en ajustes sincronizados). Marketing y Portal: `board.rs` (`BoardWidget`, guarda solo en este equipo, `ui:board:*`) |
| Tablero Kanban | 3 tarjetas y 3 columnas distintas | `tasks.rs` (`board_card`), `marketing_view.rs` (`board_card`), `views.rs` (`lead_kanban_card` + `kanban_column_pro`). El `kanban_column` del kit solo sale en la galería |
| Menús desplegables | 10 máquinas de estado propias | `mk_toggle_menu`, `neg_toggle_menu`, `lib_toggle_menu`, `pay_toggle_menu`, `portal_toggle_menu`, `ed_toggle_menu`, `toggle_page_menu`, `toggle_project_menu`, `toggle_tasks_bar_menu`, `toggle_home_context_menu` |
| Stepper numérico | 3 | `number_stepper` del kit, `stepper` en `negocio_view.rs:1434`, `stepper` en `projects.rs:574` (wizard de pasos) |
| Tarjeta base | `hero_card` (30 usos) más una propia | `card()` en `negocio_view.rs:636` |
| Cifra con etiqueta | `kpi_cell` del kit más una propia | `stat_card` en `hours.rs:353` |
| Selector en píldora | 1 envoltorio y 24 llamadas directas | `shared::segmented` solo lo usa Horas; el resto arma `sliding_tabs` + `tab_item` a mano. Permisos y Catálogo UI usan la variante subrayada |
| Cambiar estado | Menú en Campañas, clic que da vueltas en Tareas | `shared::status_menu` frente a `cycle_task` (`main.rs:4769`) y `mk_cycle_campaign` |
| Buscador de lista | 1 función con 4 anchos | `ventas_search_field` con 240, 256, 288, 384 px o variable según la pantalla |
| Botón dividido | 0 usos de `split_button` | Se imita con `button_group` |

### Medidas escritas a mano en `schwarck-desktop`

| Qué | Cantidad (`79294de`) |
| --- | --- |
| `div()` sueltos | 3.080 |
| Medidas `px(..)` | 3.518 |
| Separaciones `.gap(px(..))` | 1.127 |
| Radios `rounded(px(..))` | 336 (10 valores distintos) |
| Altos fijos `.h(px(..))` | 121 (15 en `marketing_view.rs`, 11 en `pages_view.rs`, 8 en `negocio_view.rs`) |
| Tamaños de letra `text_size(px(..))` | 109 |
| Colores `rgb(0x..)` / `hsla(..)` | 45 en 13 archivos |
| Clics sobre `div` con `cursor_pointer` | 196 |

De las 228 piezas del kit, 50 no se usan en ninguna pantalla (por ejemplo `sparkline`, `hero_list_item`, `separator_v`, `data_grid_row`, `status_label_tone`). Es la señal más clara de que se redibuja en vez de llamar.

Los altos fijos son la causa de casi todas las zonas negras: un bloque con alto fijo junto a otro que crece deja el hueco debajo.

## Lista de errores

Son 60 puntos: revisados en Windows sobre `7860b69` (compila y pasan 233 pruebas del workspace en Windows). Los puntos marcados «auditoría» salieron al leer el código.

### Marketing

| # | Problema | Tipo | Estado |
| --- | --- | --- | --- |
| 1 | La píldora Calendario/Copys no tenía bandeja, solo el deslizamiento | Componente | Corregido (verificado en código: `mk-cal-mode` usa `TabsVariant::Track`) |
| 2 | «Lo que sale» crecía sin fin y dejaba el calendario corto con zona negra debajo | Hueco negro | Corregido (verificado en código: `mk-tl-scroll` desliza dentro de la tarjeta) |
| 3 | La línea del timeline se cortaba entre días y con dos publicaciones el mismo día; puntos mal dibujados y el realce tapaba la línea | Visual | Corregido (verificado en código) |
| 4 | «Repaso del mes» con poca vida | Lógica | Corregido (verificado en código: «El mes por semanas» con cadencia, faltantes y «Planificar») |
| 5 | Copys: mismo pulido que Calendario | Visual | Corregido: cada copy es una línea del día en el Calendario |
| 6 | Tablero: la columna Publicado se cortaba sin sombra lateral | Scroll | Corregido (verificado en código: `BOARD_SHADOW`) |
| 7 | Campañas: barra de color a la izquierda sin sentido | Visual | Corregido (verificado en código) |
| 8 | Campañas: tarjeta sola con hueco al lado y el estado abajo | Disposición | Corregido (verificado en código: ocupa la fila entera) |
| 9 | Campañas: el estado debía elegirse en un menú | Componente | Corregido (`StatusPill` + `MenuState` en `schwarck-ui`) |
| 10 | Marca: cabecera de arriba a la izquierda desordenada | Disposición | Corregido (verificado en código) |
| 11 | Marca: Identidad y Estrategia con zona negra debajo de la más corta | Hueco negro | Corregido (verificado en código) |
| 12 | Marcas: barra de color arriba de cada tarjeta | Visual | Corregido (verificado en código) |
| 13 | `marketing_view.rs` sigue con 15 altos fijos que pueden abrir huecos nuevos (auditoría) | Hueco negro | Corregido en Fase 6: quedan solo portadas y gráficos |

### Widgets de Inicio, Marketing y Portal

| # | Problema | Tipo | Estado |
| --- | --- | --- | --- |
| 14 | La píldora de edición (tamaño, X, flechas) era distinta entre Inicio y Crecer | Componente | Corregido (verificado en código: `widget_grid.rs`) |
| 15 | Sin vista previa al arrastrar un widget grande | Lógica | Corregido, falta probarlo en Windows |
| 16 | Sin tirador lateral para cambiar el ancho | Componente | Corregido (verificado en código) |
| 17 | Sin fondo de puntos al personalizar | Visual | Corregido (verificado en código) |
| 18 | La rueda se atascaba con el ratón encima de un widget | Scroll | Corregido (verificado en código) |
| 19 | «Listo» salía dos veces y abría una línea propia | Componente | Corregido (verificado en código) |
| 20 | Hueco negro junto al selector en «Personalizar» del Portal | Disposición | Corregido (verificado en código: va a la derecha de las pestañas) |
| 21 | Tamaños limitados: ningún widget acepta los cinco (XS a XL); Entradas y salidas no tiene XS | Adaptación | Corregido en Fase 5 (prueba `every_widget_takes_every_size`) |
| 22 | Cifras no llenaba el alto de su vecino de fila | Adaptación | Corregido (verificado en código: `kpi_group_cols`) |
| 23 | Horas de la semana dejaba un hueco debajo | Hueco negro | Corregido (verificado en código) |
| 24 | Regla: todo widget se adapta al alto de su vecino | Adaptación | Corregido en Fase 5: la fila manda el alto y el cuerpo crece (`FillRows`) |
| 25 | Más información cuanto más grande, compacto sin perder lo importante | Adaptación | Corregido en Fase 5: `Density` y alto de 1 a 3 filas |
| 26 | La zona donde se suelta un widget necesita más lógica | Lógica | Corregido en Fase 5: `placement.rs` (hueco libre, vista previa) |
| 27 | Hay dos motores: Inicio (`WidgetMeta`, se sincroniza) y Marketing/Portal (`BoardWidget`, solo en este equipo) (auditoría) | Componente | Corregido en Fase 5: un solo `board.rs` con `BoardDef` |
| 28 | La web no conoce el tamaño XS y lo devuelve al de siempre (auditoría) | Lógica | Corregido en Fase 5: la web guarda XS y el alto |

### Trabajo

| # | Problema | Tipo | Estado |
| --- | --- | --- | --- |
| 29 | Horas: botones de copiar grises y muy separados | Componente | Corregido (verificado en código: «Copiar ▾» con fechas) |
| 30 | Horas: aviso después de copiar | Componente | Corregido (verificado en código: `push_toast`) |
| 31 | Tareas: el estado cambia con un clic que da vueltas (`cycle_task`), no con menú (auditoría) | Componente | Corregido (eliminado `cycle_task`; Inicio, Tareas Lista y tarjetas `KanbanCard` usan `StatusPill` con menú; verificado con clic real) |
| 32 | Tareas: tablero con tarjeta y columna propias, distintas de Leads y Marketing (auditoría) | Componente | Corregido (un solo `Kanban` + `KanbanColumn` + `KanbanCard` en `schwarck-ui`, adoptado en Tareas, Leads Embudo y Marketing Tablero con `Shift+rueda` y sombra lateral) |
| 33 | Horas: `stat_card` propia en vez de la cifra del kit (auditoría) | Componente | Corregido (eliminada `hours::stat_card`; ahora usa `schwarck_ui::Stat`) |
| 34 | Páginas: 11 altos fijos y un scroll horizontal sin sombra (auditoría) | Scroll | Corregido en Fase 6: la tira de plantillas usa `ScrollArea` con su sombra |

### Dinero

| # | Problema | Tipo | Estado |
| --- | --- | --- | --- |
| 35 | Cobros: «Cierre del mes pasado» y «de este mes» como botones sueltos | Componente | Corregido (verificado en código: «Copiar ▾») |
| 36 | Gastos: selector de periodo distinto al de Marketing | Componente | Corregido (verificado en código: píldora deslizante) |
| 37 | Gastos: lista distinta a la de Facturas | Componente | Corregido (verificado en código: `data_grid_shell`) |

### Negocio y Portal

| # | Problema | Tipo | Estado |
| --- | --- | --- | --- |
| 38 | Mi negocio: zonas negras bajo Tasas del día y Apariencia | Hueco negro | Corregido (verificado en código) |
| 39 | Conexiones: tarjetas de distinta altura | Disposición | Corregido (verificado en código) |
| 40 | Copias automáticas: stepper distinto y a todo lo ancho | Componente | Corregido (un solo `Stepper` cerrado en `schwarck-ui`, nunca se estira; aplicado en Copias, Negocio, Marketing y Galería) |
| 41 | Pestañas de Negocio y Permisos subrayadas, distintas del resto de la app (auditoría) | Componente | Corregido (0 usos de `TabsVariant::Underline` en `schwarck-desktop`: Negocio, Portal › Permisos y Galería usan `Tabs` en píldora; blindado con prueba) |
| 42 | Portal › Conversaciones: filtros Todas y Sin leer en la fila de pestañas | Disposición | Corregido (verificado en código) |

### Ventas

| # | Problema | Tipo | Estado |
| --- | --- | --- | --- |
| 43 | Leads › Embudo sin sombra lateral | Scroll | Corregido (verificado en código: `BOARD_SHADOW`) |
| 44 | Leads: mini widgets de Análisis arriba, visibles en Embudo y Lista | Lógica | Corregido (`PageHeader::stats` con `Stat` en Embudo y Lista; `ld-mini` verificado en prueba) |
| 45 | Leads: filtros de etapa y fuente a la derecha de las pestañas | Disposición | Corregido (`Toolbar` + `MenuButton::filter` unificados en `MenuState`) |
| 46 | Leads: buscador en la misma fila que las pestañas | Disposición | Corregido (`Toolbar` + `SearchField::Sm`, verificado en una fila a 1280 px) |
| 47 | Leads: el contador sale de la fila de la lista y va al subtítulo, como en Clientes | Disposición | Corregido (contadores en el subtítulo de `PageHeader` en Leads, Clientes, Documentos y Tareas) |
| 48 | Propuestas: orden y buscador en la fila de las pestañas de estado | Disposición | Corregido (`PageHeader` + `Tabs` + `Toolbar` + `MenuButton::filter` + `SearchField::Sm` + `ListView`, verificado a 1280 px y 760 px) |
| 49 | Cotizaciones: lo mismo | Disposición | Corregido (comparte `documents.rs` con `Toolbar` + `ListView` + `StatusPill`) |
| 50 | Facturas: lo mismo | Disposición | Corregido (comparte `documents.rs` con `Toolbar` + `ListView` + `StatusPill` de solo lectura) |
| 51 | Leads y Propuestas: el estado no se elige en menú (auditoría) | Componente | Corregido (`StatusPill` interactivo en Leads Lista, Propuestas, Cotizaciones y Tareas Lista; verificado con clic real en prueba) |
| 52 | El buscador mide 240, 256, 288, 384 px o variable según la pantalla (auditoría) | Visual | Corregido (`SearchField` cerrado con `SearchWidth::Sm` 240 px / `Md` 320 px / `Full`; eliminada `ventas_search_field`) |
| 53 | Catálogo sin desarrollar: no enseña la foto que sí se guarda, sin categorías, unidad, impuesto, orden, vista de lista ni cuántas facturas lo usan | Lógica | Corregido en Fase 7 |

### Toda la app

| # | Problema | Tipo | Estado |
| --- | --- | --- | --- |
| 54 | Atajos siempre activos (Alt+2 no escribía @) | Lógica | Corregido (verificado en Windows y limpiados los restos `Alt+1…9` en Espacios y `kbd("Ctrl K")` / `"E"` en la galería; blindado con prueba en Fase 0) |
| 55 | Avisos (toast): la barra de progreso se salía | Visual | Corregido (verificado en código: pista dentro del relleno) |
| 56 | Avisos: no se parecen al de Hero UI | Visual | Corregido (`Toast` cerrado en `schwarck-ui` con insignia de tono, borde fino, barra interior y ficha en galería; revisar en Windows) |
| 57 | Casi no hay botones con desplegable ni divididos (`split_button` tiene 0 usos) | Componente | Corregido (`SplitButton`, `MenuButton` y `CopyButton` cerrados en `schwarck-ui`; adoptados en barra superior, Horas, Cobros y Galería) |
| 58 | Sin tokens de espacio y radio: 10 radios distintos y 1.127 separaciones a mano (auditoría) | Visual | Corregido en `schwarck-ui` (`tokens/{space,radius,typography,size}.rs` + `UiTokenExt`; migración de pantallas sigue en Fases 3–8) |
| 59 | 45 colores escritos a mano fuera de la paleta (auditoría) | Visual | Corregido (0 llamadas `rgb`/`rgba`/`hsla` en producción de `schwarck-desktop`; blindado con `MAX_RAW_COLORS = 0`) |
| 60 | 10 menús con su propia lógica de abrir y cerrar (auditoría) | Componente | Corregido (`Menu` + `MenuState` único en `schwarck-ui`; unificados `shared_menu`, `status_menu`, Biblioteca, Formas, Negocio, Portal, Proyectos, Tareas barra y coordinados con `close_floating_menus`) |

## Biblioteca de componentes propuesta

La propuesta es ampliar `schwarck-ui` en vez de crear otra librería: 24 componentes con atributos cerrados que sustituyen las variantes que hoy dibuja cada pantalla. Todos se escriben como `struct` + `RenderOnce` (o `Entity` si guardan estado) y no devuelven un `Div` al que se le puedan encadenar estilos.

### Carpetas

```text
desktop/crates/schwarck-ui/src/
  tokens/        color.rs (lo que ya hay), space.rs, radius.rs, type.rs, size.rs
  primitives/    surface.rs, stack.rs (Row / Col con gap por token), text.rs
  actions/       button.rs, icon_button.rs, split_button.rs, menu_button.rs, copy_button.rs
  inputs/        search_field.rs, stepper.rs, select.rs, segmented.rs
  display/       card.rs, stat.rs, status_pill.rs, chip.rs, empty.rs, timeline.rs
  layout/        page.rs (PageHeader + Toolbar), list_view.rs, kanban.rs, scroll_area.rs
  overlays/      menu.rs (un solo MenuState), toast.rs, dialog.rs, popover.rs
  widgets/       board.rs (motor único), widget_frame.rs, density.rs
  gallery/       la galería actual de catalog_view.rs, una ficha por componente
```

### Tokens

| Token | Valores | Sustituye |
| --- | --- | --- |
| `Space` | `Xs` 4, `S` 8, `M` 12, `L` 16, `Xl` 24, `Xxl` 32 px | 1.127 `.gap(px(..))` y los rellenos a mano |
| `Radius` | `Control` 12, `Card` 16, `Panel` 24, `Pill` lleno | 10 radios distintos |
| `TextStyle` | `Caption`, `Body`, `BodyStrong`, `Title`, `Display`, `Figure` | 109 `text_size(px(..))` |
| `ControlSize` | `Sm` 32, `Md` 36, `Lg` 44 px de alto | altos de botones, campos y steppers |
| Colores | Solo la `Palette` y `Tone` actuales | 45 colores a mano |

### Componentes

| Componente | Atributos y variantes | Sustituye a |
| --- | --- | --- |
| `Card` | `variant` (Default, Secondary, Outline), `padding` (S, M, L), `header(título, acción)`, `fill_height()` | `hero_card` + estilos encadenados, `card()` de Negocio |
| `Stat` | `label`, `value`, `trend`, `hint`, `size` (S, M, L), `on_click` | `kpi_cell`, `stat_card` de Horas |
| `StatusPill` | `status`, `options`, `on_pick`; siempre píldora con color y menú | `status_menu`, `cycle_task`, `mk_cycle_campaign` |
| `Segmented` | `items(clave, icono, texto)`, `active`, `on_pick`, `size` | 24 `sliding_tabs` armados a mano |
| `Tabs` | `items`, `active`, `trailing(acciones)`; una sola variante para pestañas de página | Pestañas subrayadas de Negocio y Permisos |
| `Toolbar` | `left(pestañas)`, `filters(..)`, `search(SearchField)`, `actions(..)`; todo en una fila que baja a dos si no cabe | Filas de filtros de Leads, Propuestas, Cotizaciones, Facturas, Catálogo |
| `SearchField` | `placeholder`, `width` (S 240, M 320), `on_change` | `ventas_search_field` con 4 anchos |
| `Button` | `variant`, `size`, `icon`, `loading` | Ya existe: `hero_button*` |
| `SplitButton` | acción principal + `menu(items)` | `button_group` usado como botón dividido |
| `MenuButton` | `label`, `items(título, descripción, icono)`, `on_pick` | Botones sueltos que abren un menú propio |
| `CopyButton` | `options(título, qué copia, fechas)`, `on_copy`; lanza el aviso | `copy_menu_button` (subirlo al kit) |
| `Stepper` | `value`, `min`, `max`, `step`, `suffix`, `size`; nunca se estira | 3 steppers |
| `Menu` + `MenuState` | un solo estado de «qué menú está abierto» para toda la app | 10 `*_toggle_menu` |
| `Toast` | `tone`, `title`, `body`, `action`, `duration`; barra dentro de la tarjeta | El aviso actual |
| `ListView` | `columns`, `rows`, `group_by`, `selectable`, `empty` | `data_grid_shell` + armado a mano en cada lista |
| `Kanban` | `columns(estado, icono, tono)`, `card(KanbanCard)`, `on_move`; con sombra lateral siempre | 3 tableros |
| `KanbanCard` | `title`, `meta`, `chips`, `progress`, `menu` | `board_card` x2, `lead_kanban_card` |
| `ScrollArea` | `axis`, `shadow` (siempre), `max_height` | `overflow_*_scroll` + `scroll_shadow` sueltos |
| `Timeline` | `items(hora, punto, contenido)`, `group_by_day`, `max_height` | La línea de «Lo que sale» |
| `EmptyState` | Ya existe | — |
| `PageHeader` | Ya existe; añadir `stats(..)` para los mini widgets de Leads | — |
| `WidgetBoard` | `Entity` con `catalog`, `layout`, `editing`; guarda en ajustes sincronizados | Los dos motores (`views.rs` y `board.rs`) |
| `WidgetFrame` | `title`, `icon`, `size`, `density`, `actions`; el cuerpo siempre llena el alto | `widget`, `widget_pro` |
| `Density` | `Compact` (XS, S), `Regular` (M), `Expanded` (L, XL); cada widget dibuja las tres | Ramas sueltas por tamaño |

### Reglas

1. Una pantalla no puede dibujar su propia versión de algo que esté en esta tabla. Si falta una variante, se añade al componente.
2. Nada de `px(..)` ni colores en `schwarck-desktop`: solo tokens. Excepciones en una lista corta y comentada.
3. Ningún bloque de contenido lleva alto fijo; se usa `fill_height()` o `ScrollArea` con `max_height`.
4. Todo widget acepta los cinco tamaños (XS a XL) y dibuja sus tres densidades. Si a un tamaño no le cabe algo, lo resume; no lo deja vacío.
5. Todo scroll horizontal o vertical va en `ScrollArea`, que siempre pone la sombra.
6. Ninguna tecla nueva: sin atajos ni funciones de teclado.
7. Una prueba en `cargo test` cuenta `div()`, `px(` y colores en `schwarck-desktop` y falla si suben respecto al número guardado.

## Plan por fases

El orden importa: primero tokens y componentes, después pantallas. Si se siguen arreglando pantallas sin componentes, cada arreglo se rehace la próxima vez que se toque esa zona.

| Fase | Qué se hace | Depende de | Cierra | Estado | Qué mirar en Windows |
| --- | --- | --- | --- | --- | --- |
| 0. Medir | Prueba que cuenta `div()`, `px(` y colores en `schwarck-desktop` y falla si suben (`tests/ui_metrics_guard.rs`: base `div()=3094`, `px()=4028`, `colors=61`, `.h(px())=119`) | — | Regla 7, Regla 6 (guard) | Hecha | Nada visual |
| 1. Tokens | `Space`, `Radius`, `TextStyle`, `ControlSize` (`tokens/{color,space,radius,typography,size}.rs` + `UiTokenExt`); aplicados dentro de `schwarck-ui` y `MAX_RAW_COLORS = 0` en `schwarck-desktop` | 0 | 58 (kit), 59 | Hecha | Capturas antes y después de Inicio, Facturas, Marketing y Mi negocio: deben verse igual |
| 2. Componentes base | `Toolbar`, `SearchField`, `PageHeader`, `Card`, `Stat`, `Segmented`, `Tabs`, `Stepper`, `StatusPill`, `SplitButton`, `MenuButton`, `CopyButton`, `Menu` + `MenuState`, `Toast`, `ScrollArea` cerrados en `schwarck-ui`, adoptados y con pestaña «Kit base (Fase 2)» en la galería (`div()=3076`, `px()=3987`, `colors=0`, `.h(px())=117`) | 1 | 33, 40, 41, 52, 56, 57, 60 | Hecha | La galería (pestaña «Kit base (Fase 2)») en tema claro y oscuro; menús junto al borde derecho e inferior; la onda en las píldoras; Portal › Permisos en píldora; buscadores a 240/320 px |
| 3. Listas de Ventas | `ListView` cerrado en `schwarck-ui` + `PageHeader::stats` + `Toolbar` + `MenuButton::filter` + `StatusPill` en Leads, Propuestas, Cotizaciones, Facturas, Clientes, Gastos, Cobros, Catálogo y Tareas en lista; eliminado `cycle_task` (`div()=3021`, `px()=3918`, `colors=0`, `.h(px())=113`) | 2 | 44 a 50, 51, 31 (lista/inicio) | Hecha | Pestañas, filtros y buscador en una fila a 1280 px y en dos en una ventana estrecha; contadores en el subtítulo; menú de estado (`StatusPill`) en Leads Lista, Propuestas, Cotizaciones, Tareas Lista e Inicio |
| 4. Kanban único | `Kanban` + `KanbanColumn` + `KanbanCard` cerrados en `schwarck-ui` con `StatusPill`, sombra lateral (`72 px`) y `Shift+rueda` unificados en Tareas, Leads Embudo y Marketing Tablero; eliminado `lead_card_menu` (`div()=2981`, `px()=3843`, `colors=0`, `.h(px())=110`) | 2 | 31, 32 | Hecha | Shift + rueda y touchpad en los 3 tableros, sombras a los lados, mover tarjetas entre columnas y cambiar estado desde el `StatusPill` de cada tarjeta |
| 5. Motor único de widgets | `WidgetBoard` + `WidgetFrame` + `Density`; migrar Inicio, Marketing y Portal; todo se guarda en los ajustes sincronizados; la web aprende XS | 1, 2 | 21, 24 a 28 | Hecha | Cada widget en los cinco tamaños junto a un vecino alto; arrastrar uno grande con vista previa; soltar en un hueco |
| 6. Huecos negros | Tableros Kanban, chat del Portal y calendario llegan al fondo de la ventana y llenan el ancho; una sola cabecera (`PageHeader` con volver, avatar, etiqueta y mini widgets), una sola tarjeta (`panel`, `icon_panel`), una sola rejilla (`card_grid`), una fila de pestañas, filtros y buscador en las 21 secciones; Horas usa la tabla de Facturas; un solo juego de campos (`input_box`, `area_box`, `labeled`, `title_input`); prueba `every_screen_draws` (`div()=2816`, `px()=3539`, `.h(px())=101`) | 2 | 5, 13, 34 | Hecha | Tareas, Leads y Marketing › Tablero con pocas tarjetas; Portal › Conversaciones; Horas; fichas de cliente, proyecto, factura, marca y publicación |
| 7. Catálogo | Pantalla propia (`servicios_view.rs`) y reglas en `schwarck_core::catalog`: foto grande en cada tarjeta (se pone tocándola), categoría, cómo se cobra, impuesto, archivar, tarjetas o lista, en cuántos documentos sale (por `catalogId` o por nombre) y «Facturar» con cotizar, proponer o añadir a un borrador; la foto sale también en el selector del editor, en la ficha y la hoja del documento y en el PDF, y la unidad en todos ellos y en la página del cliente | 3 | 53 | Hecha | Poner una foto tocando la tarjeta y verla en la factura y en el PDF; cobrar por hora y ver «3 horas» en la hoja |
| 8. Resto de pantallas | Una sola tira de pestañas (`count_tabs`), una fila de lista (`ListRow`), un menú «⋮» (`more_menu`) y un selector (`pick_menu`) en todas las secciones; las medidas que existen como token se escriben con él; fuera 16 funciones del kit que no usaba nadie; el guardián impide volver a dibujarlas a mano (`div()=2725`, `px()=2202`, `.h(px())=101`). De paso: «Por cobrar» de Inicio usa la misma regla que Cobros (contaba borradores) | 2 a 7 | Regla 1 | Hecha | Una vuelta completa por las 21 secciones, en ancho y en estrecho |
| Pulido integral (Olas 1–6) | Auditoría visual con GPU (`shots.rs`) a 1440 px en las 6 zonas y el editor: `SplitButton` y `button_group` con ondas por esquina (`ripple_corners`), `StatusPill`/`Segmented`/`Tabs` sin estirarse, `slider_track` unificado, `widget_footer`/`info_row`/`code_pill` en `schwarck-ui`, Kanban de 5 columnas a 1440 px, `StatusPill` interactivo en Proyectos y sus tareas, buscador y subtítulos limpios en Horas, menú «⋮» en Gastos y «Ver como tabla» en cabecera de Dinero, 10 pestañas del Portal sin recortes, desbordes corregidos en Marketing y Conexiones, tokens `Radius::Sm` y `TextStyle::Micro` vigilados por el guardián (`div()=2684`, `px()=2022`, `colors=0`, `.h(px())=75`) | 8 | Reglas 1 a 7 | Hecha | Revisar `Schwarck-Desktop.exe` en el Escritorio recorriendo Inicio, Ventas, Editor de facturas, Trabajo, Dinero, Crecer (Marketing y Portal) y Negocio |
| Entregas 16 dic (`eb193e0`..`8be2392`) | Nuevas piezas en `schwarck-ui` (`studio.rs`, `pages_ui.rs`, `work_ui.rs`, `AreaResizeGrip` / `resizable_field_frame`, `accordion_item_shell`, `table_col_head_row`). Subbarra de Portal en una sola línea con scroll horizontal exclusivo y sombra; tarjetas con blur en Marketing › Resultados; modal de Cliente en 2 columnas; pop-up del temporizador centrado con `timer_btn_bounds` y sombra; paneles animados del editor de documentos; corrección del crash `0xc0000409` en Páginas (`.hidden()` en hover → `opacity`); 8 bloques ricos + widget `pinned_pages` (25 widgets); rediseño de Tareas (Resumen, asistente flotante de 5 pasos, modal de detalle, modal de resumen diario) y enlace Dinero-Ventas + gastos recurrentes + modal **Estado de negocio** (`div()=2657`, `px()=2007`, `colors=0`, `.h(px())=73`) | Olas 1–6 | Reglas 1 a 7 | Hecha | Revisado con 20 capturas GPU a 1440×920 y 1440×2600; probar en Windows el `.exe` release (65,97 MB) |

### Riesgos

- **Dos hilos en `main` a la vez.** Cada fase tiene dueño de sus archivos; `main.rs` (7.774 líneas) y `views.rs` (5.597) son los puntos de choque.
- **Nada se ha compilado en Windows.** Cada fase termina con una compilación y pruebas en Windows y la lista de la columna de Windows.
- **Disposiciones guardadas.** Al unir los motores de widgets hay que leer una vez lo guardado en `ui:board:*` y pasarlo a los ajustes, o Marketing y Portal vuelven a la disposición de siempre.
- **La web y el teléfono.** XS y los campos nuevos del Catálogo necesitan el mismo cambio en la web y en el contrato `shared/sync-contract.json`; si no, la web los borra al guardar.
- **Cambios que se notan sin querer.** Los tokens redondean medidas (por ejemplo 14 px a 12 o 16). Por eso la fase 1 compara capturas antes de seguir.
