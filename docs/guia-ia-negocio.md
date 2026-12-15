# Negocio de Schwarck: guía para una IA

Esta guía es para ti, la IA que va a trabajar con el calendario de contenido del estudio Schwarck. Explica cómo conectarte, qué puedes hacer, qué no y cómo hacerlo sin estropear nada. Vale para cualquier IA, no solo para Claude.

No lleva ninguna llave dentro. La dirección secreta o la llave te la da el dueño aparte.

Actualizada el 14 de diciembre de 2026 (`negocio-mcp` versión 6 y `negocio-api` versión 1).

## Lo mínimo, para pegar como instrucciones

```text
Trabajas con el negocio del estudio Schwarck (marketing y ventas) a través del conector «Negocio».

1. Empieza siempre por ver_negocio y ver_calendario. No inventes marcas, campañas ni fechas: si falta una campaña, pregunta antes de crearla.
2. Lo que creas entra como «idea», o como «guion» si ya trae guion y copy. Aprobar, programar, publicar o borrar solo cuando el dueño lo pida, y para borrar, después de que lo confirme.
3. Antes de cargar más de 5 publicaciones, enseña la lista y espera su visto bueno.
4. Carga todo el lote en una sola llamada (hasta 60). Si una falla, no se carga ninguna: corrige y repite.
5. Si una carga se corta o no responde, mira ver_calendario antes de repetirla. Repetir a ciegas duplica.
6. Mira en ver_negocio, en esta_conexion, qué permisos tienes. Si te falta uno, díselo al dueño: no lo intentes por otro camino.
7. Fechas AAAA-MM-DD y horas HH:MM, en hora de Venezuela.
8. En Ventas, busca antes el cliente y los servicios: no inventes precios ni dupliques clientes. Los documentos, en borrador; emitirlos y apuntar cobros, solo cuando el dueño lo pida.
9. No escribas nunca la dirección secreta ni la llave en un mensaje, un archivo o un enlace.
10. Al terminar, di qué creaste o cambiaste, con sus ids.
```

## Dos puertas de entrada

| | Conector MCP (`negocio-mcp`) | API (`negocio-api`) |
|---|---|---|
| Para quién | Una IA que admite conectores MCP | Un programa, una automatización o una IA sin MCP |
| Con qué entras | Una dirección secreta, la misma para todo el estudio | Una llave por aplicación, con sus permisos |
| Con qué permisos | Los de su conexión. La dirección de antes, todo Marketing | Los de su llave |
| Marcas | Ver, crear y completar; subir su logo y sus imágenes | Ver, crear y cambiar |
| Campañas | Ver, crear y cambiar las que no han terminado; nunca terminarlas | Ver, crear y cambiar, también terminarlas y apuntar lo gastado |
| Publicaciones | Crear y cambiar; con permiso, también aprobar, programar y dar por publicadas | Crear y cambiar; con permiso, también aprobar, programar y dar por publicadas |
| Imágenes y vídeos | Subirlos a las marcas, al calendario y a la biblioteca | No |
| Resultados (alcance, clics…) | Apuntar, con permiso | Apuntar |
| Copy de Facebook aparte | Sí | Sí |
| Evita duplicados al reintentar | No: hay que mirar antes | Sí, con `referencia` |
| Límite | 20 mensajes por petición | 120 peticiones por minuto y llave |

Las dos escriben en la misma base. Usa el MCP si tu herramienta lo admite. Usa la API si necesitas apuntar lo gastado o los resultados, terminar campañas, programar, o si el dueño quiere poder quitarte el acceso a ti sin afectar a los demás.

# Parte 1. El conector MCP

## Conectarse

### De dónde sale la dirección

Cada IA tiene su **conexión**. La crea el dueño en el escritorio o en el teléfono, en **Mi negocio › Conexiones › Nueva conexión**, con un nombre y lo que puede tocar. Se enseña una sola vez y tiene esta forma:

```text
https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-mcp/nk_<SECRETO>
```

La misma llave `nk_…` vale también para la API, con los mismos permisos. Si se filtra, el dueño quita esa conexión y las demás siguen funcionando.

Sigue valiendo la **dirección de antes**, la que no empieza por `nk_` y se crea en Crecer › Marketing › Conectar MCP. Es una sola para todo el estudio y tiene los permisos de Marketing: marcas, campañas, publicaciones (también aprobar, programar y publicar) y resultados. No borra nada que no haya creado ella.

El secreto es la llave: quien tenga la dirección completa puede leer y escribir lo que permite. Trátala como una contraseña.

### En cada herramienta

**Claude (web, escritorio y móvil):** Ajustes › Conectores › Añadir conector personalizado, y pega la dirección. No pide usuario ni contraseña.

**Claude Code:**

```bash
claude mcp add --transport http negocio "https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-mcp/<SECRETO>"
```

**Otras herramientas que se configuran con un archivo.** Casi todas usan algo parecido a esto. El nombre de la clave cambia según la herramienta (`url`, `serverUrl` o `httpUrl`), así que mira su documentación:

```json
{
  "mcpServers": {
    "negocio": {
      "type": "http",
      "url": "https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-mcp/<SECRETO>"
    }
  }
}
```

**Si la herramienta deja poner cabeceras,** es mejor no llevar el secreto en la dirección:

```text
URL:      https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-mcp
Cabecera: Authorization: Bearer <SECRETO>
```

Sigue el protocolo MCP estándar, pero no se ha probado con cada herramienta. Si la tuya no conecta, haz primero la comprobación a mano de más abajo: así sabes si falla la dirección o la herramienta. Con las que exigen OAuth o un inicio de sesión no funciona; en ese caso usa la API.

### Cómo habla, por si te conectas a mano

- Es MCP por HTTP («Streamable HTTP») sin sesión. Cada mensaje es un `POST` con JSON-RPC 2.0 y la respuesta llega en JSON, no en flujo.
- `GET` y `DELETE` responden `405`: no hay canal abierto ni sesión que cerrar.
- Métodos: `initialize`, `ping`, `tools/list` y `tools/call`. No hay recursos ni plantillas de prompt.
- Versiones del protocolo: `2025-11-25`, `2025-06-18`, `2025-03-26` y `2024-11-05`.
- Admite lotes de hasta 20 mensajes. Una notificación sola responde `202` sin cuerpo.

Para comprobar que entras:

```bash
curl -X POST "https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-mcp" \
  -H "Authorization: Bearer <SECRETO>" -H "content-type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"ver_negocio","arguments":{}}}'
```

## Quién controla qué

**El dueño, desde el escritorio o el teléfono, en Mi negocio › Conexiones:**

- **Crear una conexión por cada IA,** con su nombre y lo que puede tocar. Puede quitar una sin tocar las demás.
- **Ver cuándo se usó por última vez** cada una.
- **Decidir.** Tú aprobar, programar, publicar o borrar solo lo haces cuando él te lo pide. Para borrar, además, después de que lo confirme.

Lo que crea una conexión queda apuntado con origen `claude` y el nombre de la conexión, para saber quién lo hizo.

**Los permisos de una conexión:**

| Permiso | Qué deja hacer |
|---|---|
| `marcas:leer`, `marcas:escribir` | Ver las marcas; crearlas, completarlas y subir su logo y sus imágenes |
| `campanas:leer`, `campanas:escribir` | Ver las campañas; crearlas y cambiarlas |
| `publicaciones:leer`, `publicaciones:escribir` | Ver el calendario; crear y cambiar publicaciones en idea, guion o diseño, y subir sus imágenes y vídeos |
| `publicaciones:publicar` | Pasarlas a aprobado, programado o publicado, y cambiarlas en cualquier etapa |
| `resultados:escribir` | Apuntar el alcance, los me gusta, los clics… |
| `archivos:escribir` | Subir archivos sueltos a la biblioteca de Mi negocio › Archivos |
| `clientes:leer`, `clientes:escribir` | Ver los clientes; crearlos y completarlos |
| `leads:leer`, `leads:escribir` | Ver los leads; crearlos, moverlos de etapa, apuntar lo hablado y pasarlos a cliente |
| `catalogo:leer`, `catalogo:escribir` | Ver los servicios; añadirlos, cambiarlos y ponerles foto |
| `documentos:leer`, `documentos:escribir` | Ver propuestas, cotizaciones, facturas y recibos; prepararlos en borrador |
| `documentos:emitir` | Emitir un borrador: desde ahí tiene número y no se cambia |
| `cobros:escribir` | Apuntar los cobros de las facturas, con su recibo si se pide |
| `borrar` | Quitar lo que el dueño pida, aunque no lo haya creado la conexión |

Hay más permisos (`trabajo`, `paginas`, `gastos`, `espacios`, `ajustes`, `archivos:leer` y `portal`) para las partes de la app que el conector irá abriendo. Hoy no tienen herramientas.

**Lo que el conector nunca hace,** aunque se lo pidas:

- Terminar una campaña, o cambiar una que ya terminó.
- Tocar los anuncios de una campaña o lo gastado.
- Borrar marcas o campañas.
- Cambiar, anular o borrar un documento emitido, ni enviárselo al cliente.
- Cambiar los datos fiscales por empresa de un cliente: van en la ficha del espacio, en la app.
- Borrar del todo: lo que quita queda guardado en Supabase y se puede recuperar.

## Las herramientas

Hay treinta y cinco, pero cada conexión ve solo las de sus permisos. Aquí van las de Marketing; las de Ventas tienen su apartado, «Ventas».

### `ver_negocio`

Sin parámetros. Úsala siempre la primera. Devuelve un JSON con:

- `hoy`: la fecha de hoy en Venezuela.
- `esta_conexion`: su `nombre` y sus `permisos`.
- `marcas`: de cada una, `id`, `nombre`, `usuario`, `sector`, `tono`, `publico`, `pilares` (lista), `hashtags`, `cadencia_semanal`, `llamada_a_la_accion`, `enlace`, `tiene_logo` (sí o no) e `imagenes` (cuántas tiene).
- `campanas`: las que no han terminado, con `id`, `nombre`, `marca`, `estado` (`planned` es planificada y `active` es en marcha), `desde`, `hasta`, `objetivo`, `tipo`, `enlace`, `mensaje_clave` y `por_semana`.
- `este_mes_por_etapa`: cuántas publicaciones hay en cada etapa.
- `proximas`: las 15 siguientes que aún no han salido.
- `formatos`, `papeles` y `categorias`: los valores que se admiten.

### `ver_marca`

Parámetro: `marca` (id o nombre). Devuelve todo lo de una marca: sus datos, `colores`, `grupos_hashtags`, `tipografia`, `pautas`, `icono`, su `logo` e `imagenes` (cada una con su `id`, `titulo`, `nota` y un `enlace` para verla durante una hora) y sus `campanas`.

### `ver_calendario`

| Parámetro | Qué es |
|---|---|
| `desde`, `hasta` | `AAAA-MM-DD`. Si faltan, de hoy a 45 días |
| `marca` | Id o nombre |
| `estado` | `idea`, `guion`, `diseno`, `aprobado`, `programado` o `publicado` |

Devuelve una línea por publicación, con su id, hasta 300. Si una fecha está mal escrita no da error: usa la de por defecto. Comprueba las fechas que salen en la respuesta.

### `ver_publicacion`

Parámetro: `id`. Devuelve todo lo de una publicación, incluidos `guion`, `copy`, `copy_facebook`, `notas`, `enlace` y `resultados`. Los resultados vienen con sus claves en inglés: `reach`, `likes`, `comments`, `saves`, `shares`, `clicks` y `follows`. El campo `origen` dice quién la creó: `estudio`, `claude` (este conector) o `api`.

También trae sus imágenes y vídeos: `portada` (la que se ve en el calendario) y `archivos`, cada uno con su `id`, `nombre`, `tipo` y un `enlace` que vale una hora.

### `crear_publicaciones`

Parámetro: `publicaciones`, una lista de 1 a 60. Es todo o nada: si una tiene un error no se carga ninguna, y la respuesta dice cuáles corregir por su posición.

### `editar_publicacion`

Parámetros: `id` y `cambios`. Manda solo los campos que cambian; el resto queda igual. Sin el permiso de publicar, solo funciona en «idea» y «guion». Con él, en cualquier etapa.

### `apuntar_resultados`

Parámetros: `id`, `resultados` y, si la tienes, `enlace` (la publicación en la red). En `resultados` van `alcance`, `me_gusta`, `comentarios`, `guardados`, `compartidos`, `clics` y `seguidores`, como números enteros. Solo cambia los que mandes; los demás se quedan.

### `borrar_publicacion`

Parámetros: `id` y `confirmado`. Sin más, solo quita ideas que creó un conector y que siguen en «idea». Con el permiso `borrar` quita cualquiera, pero solo si el dueño lo pidió y lo confirmó: entonces manda `confirmado` en `true`. Se puede recuperar.

### `crear_marcas`

Parámetro: `marcas`, una lista de 1 a 20. Si ya existe una con el mismo nombre se la salta y te lo dice: usa `editar_marca` para completarla.

### `editar_marca`

Parámetros: `marca` (id o nombre) y `cambios`. Manda solo lo que cambia.

### `subir_archivo`

Sube una imagen, un vídeo o un documento y lo deja en su sitio. El archivo puede venir de dos maneras, pero solo de una a la vez:

- `enlace`: una dirección https pública. También vale un enlace de Google Drive o de Dropbox compartido con «cualquiera con el enlace», o lo que exporta Canva.
- `contenido`: el archivo en base64, hasta 8 MB, con su `nombre` y la extensión (`logo.png`). Es para lo pequeño, como un SVG o un icono.

| Parámetro | Qué es |
|---|---|
| `para` | `logo_marca`, `recurso_marca` (una imagen más de la marca), `publicacion` (su imagen o vídeo), `servicio` (la foto de un servicio del catálogo) o `biblioteca` (Mi negocio › Archivos) |
| `marca` | Para `logo_marca` y `recurso_marca`: id o nombre |
| `publicacion` | Para `publicacion`: su id |
| `servicio` | Para `servicio`: su id o su nombre |
| `titulo`, `nota` | Para `recurso_marca`: cómo se llama la imagen y una nota corta |
| `portada` | Para `publicacion`: si es la que se ve en el calendario. Si no lo dices, solo lo es cuando aún no tiene ninguna |
| `nombre` | El nombre del archivo, con su extensión |

A una marca y a un servicio solo van imágenes (png, jpg, webp, gif, avif o svg). A una publicación, imágenes o vídeos (mp4, webm o mov). A la biblioteca, también PDF, documentos de Office, audio y fuentes. El tope es de 50 MB por archivo.

Un logo nuevo sustituye al anterior. Las imágenes de una publicación se suman: un carrusel lleva varias.

### `pedir_subida` y `terminar_subida`

Para quien puede mandar archivos por HTTP, como Claude Code o un programa, y tiene el archivo en su equipo. `pedir_subida` lleva los mismos parámetros que `subir_archivo` (menos `enlace` y `contenido`), con el `nombre` obligatorio. Devuelve:

- `url` y `metodo` (`PUT`): adónde mandar el archivo, tal cual, en el cuerpo.
- `cabeceras`: el `content-type` que hay que poner.
- `subida`: el vale para `terminar_subida`. Vale 2 horas y solo para esta conexión.

Después de subirlo, `terminar_subida` con su `subida` lo deja en la marca, la publicación o la biblioteca.

### `quitar_archivo`

Parámetros: `para` (`logo_marca`, `recurso_marca`, `publicacion` o `servicio`), la `marca`, la `publicacion` o el `servicio`, y con `recurso_marca` y `publicacion` el `archivo` (su id, de `ver_marca` o `ver_publicacion`). Si quitas la portada de una publicación, pasa a serlo la siguiente imagen. El archivo queda guardado en Supabase.

### `crear_campanas`

Parámetro: `campanas`, una lista de 1 a 10. Es todo o nada, como las publicaciones. Si su marca ya tiene una campaña con el mismo nombre, se la salta y te lo dice: usa `editar_campana` para completarla.

### `editar_campana`

Parámetros: `campana` (id o nombre) y `cambios`. Manda solo lo que cambia. Sus anuncios, lo gastado y el reparto por formato y por papel se quedan como estaban. No sirve para una campaña que ya terminó.

## Los campos de una publicación

| Campo | Obligatorio | Valores y límite |
|---|---|---|
| `marca` | Sí | Id o nombre, sin importar mayúsculas |
| `titulo` | Sí | Hasta 160 caracteres. Es el nombre interno, no el copy |
| `fecha` | Sí | `AAAA-MM-DD` |
| `formato` | Sí | `reel`, `carrusel`, `imagen`, `historia` o `video` (vídeo largo) |
| `hora` | No | `HH:MM` en 24 horas. Si falta, 12:00 |
| `papel` | No | `atraccion` (gente nueva), `autoridad` (enseña), `conversion` (lleva a la acción) o `comunidad`. Si falta, `atraccion` |
| `categoria` | No | `Lanzamiento`, `Producto`, `Educativo`, `Testimonio`, `Detrás de cámaras`, `Promoción`, `Comunidad` o `Tendencia`. Si falta, `Producto` |
| `pilar` | No | Uno de los pilares de la marca. Hasta 120 |
| `campana` | No | Id o nombre de una campaña que exista. Vacío la saca de la campaña |
| `estado` | No | `idea` o `guion`. Con el permiso de publicar, también `diseno`, `aprobado`, `programado` o `publicado`, solo si el dueño lo pide |
| `guion` | No | Guion visual, por tiempos o por diapositivas. Hasta 4000 |
| `copy` | No | El texto para Instagram. Hasta 2200 |
| `copy_facebook` | No | El texto para Facebook, si es distinto. Hasta 5000 |
| `hashtags` | No | Separados por espacios, hasta 600. Si faltan, los de la marca |
| `notas` | No | Indicaciones para producirla. Hasta 2000 |
| `enlace` | No | La publicación ya en la red: `https://…` |

Las imágenes y los vídeos no van aquí: se suben con `subir_archivo`.

**Tres cosas que no avisan:**

- Un texto que pasa del límite **se corta** sin error. Cuenta los caracteres antes.
- Un `papel` o una `categoria` que no existen se cambian por el valor por defecto al crear.
- Sin el permiso de publicar, cualquier `estado` que no sea `guion` deja la publicación en `idea`.

## Los campos de una marca

Solo `nombre` es obligatorio.

| Campo | Qué es y límite |
|---|---|
| `nombre` | Hasta 80 |
| `usuario` | Su usuario en redes. La arroba se añade sola |
| `sector` | A qué se dedica, en una línea. Hasta 200 |
| `tono` | Cómo habla y cómo no. Hasta 1500 |
| `publico` | A quién le habla. Hasta 1500 |
| `pilares` | Lista, hasta 12 |
| `hashtags` | Separados por espacios. Hasta 600 |
| `grupos_hashtags` | Lista de grupos con nombre, hasta 12: `Finanzas: #ahorro #presupuesto` |
| `cadencia` | Publicaciones por semana, de 0 a 30 |
| `seguidores` | Número |
| `cta` | Su llamada a la acción. Hasta 300 |
| `enlace` | Tiene que empezar por `http://` o `https://` |
| `colores` | `principal`, `secundario` y `acento`, en hexadecimal: `#1d2126` |
| `tipografia` | Hasta 200 |
| `pautas` | Qué imágenes usar y qué evitar. Hasta 2000 |
| `icono` | `briefcase`, `rocket`, `megaphone`, `heart`, `star`, `bulb`, `globe`, `house`, `persons`, `shield`, `bolt`, `palette`, `code`, `book`, `chart`, `box`, `phone`, `wallet`, `flag`, `sparkles`, `tag`, `display`, `money`, `calendar`, `picture`, `wrench`, `thumbs` o `pin` |

## Los campos de una campaña

Al crear, `nombre` y `marca` son obligatorios.

| Campo | Qué es y límite |
|---|---|
| `nombre` | Hasta 120. No puede repetirse dentro de la misma marca |
| `marca` | Id o nombre, sin importar mayúsculas. La campaña va al espacio de su marca |
| `estado` | `planificada` (por defecto) o `en_marcha`. Terminarla lo hace el dueño |
| `desde`, `hasta` | `AAAA-MM-DD`. Si faltan al crear, de hoy a 30 días. `hasta` no puede ir antes que `desde` |
| `objetivo` | Lo que se quiere conseguir, con tus palabras. Hasta 1000 |
| `tipo` | `reconocimiento`, `trafico`, `interaccion`, `clientes_potenciales`, `app` o `ventas` (los objetivos de Meta) |
| `enlace` | La página a la que llevan sus publicaciones. Tiene que empezar por `http://` o `https://` |
| `mensaje_clave` | La idea que repiten todas sus piezas. Hasta 300 |
| `por_semana` | Publicaciones por semana, de 0 a 30 |
| `redes` | Lista de `instagram`, `tiktok`, `facebook`, `youtube`, `linkedin` o `whatsapp` |
| `presupuesto` | Lo que se piensa gastar en anuncios |
| `moneda` | `USD` (por defecto), `EUR`, `USDT` o `VES` |
| `leads_esperados` | Cuántos clientes potenciales se esperan |
| `notas` | Para el equipo. Hasta 4000 |

En `ver_negocio`, el `estado` sale como `planned` o `active` y el `tipo` con su nombre en español («Clientes potenciales»). Al escribir se usan los valores de esta tabla.

Una campaña nueva entra con el mismo color y la misma moneda que le pondría el escritorio, y con lo gastado en 0.

## Ventas

Clientes, leads, catálogo, documentos y cobros, con las mismas reglas y los mismos cálculos que las apps. Todo importe va en su moneda: `USD`, `EUR`, `USDT` o `VES`. Las fechas, `AAAA-MM-DD`.

Donde se pide un cliente o un lead, vale su id, su correo o su nombre. Un servicio, por su id o su nombre. Un documento, por su id o su número (`FAC-2026-0001`). Si un nombre lo comparten varios, te lo dice y hay que usar el id.

### Clientes

- `ver_clientes`: hasta 300, con su id. `buscar` filtra por nombre, empresa o correo.
- `ver_cliente`: parámetro `cliente`. Todo lo suyo, con sus datos fiscales por empresa y, con permiso de documentos, sus documentos y lo facturado, cobrado y pendiente en cada moneda.
- `crear_clientes`: parámetro `clientes`, de 1 a 50. Es todo o nada. El que ya existe con el mismo correo (o el mismo nombre, si no tiene correo) se salta y te lo dice.
- `editar_cliente`: `cliente` y `cambios`, solo lo que cambia.

| Campo | Qué es |
|---|---|
| `nombre` | Obligatorio al crear. Hasta 120 |
| `empresa`, `correo`, `telefono`, `rif`, `web`, `direccion` | Sus datos. El correo tiene que ser válido y no puede ser el de otro cliente |
| `moneda` | En la que se le factura |
| `notas` | Notas internas. Hasta 4000 |

Si un cliente factura con varias empresas, sus datos fiscales van por espacio y se cambian en la app, en la ficha del espacio. Un documento de ese espacio los lleva solo.

### Leads

- `ver_leads`: filtra por `etapa` y con `buscar`.
- `crear_leads`: parámetro `leads`, de 1 a 50. Hace falta `nombre` o `empresa`.
- `editar_lead`: `lead` y `cambios`. Al cambiar la `etapa` queda en su historial, con la fecha de ganado o perdido.
- `anotar_lead`: `lead`, `tipo` (`message`, `call`, `email`, `meeting` o `note`) y `texto`: lo hablado, en su historial.
- `lead_a_cliente`: `lead`. Lo pasa a cliente, o lo enlaza con el que ya tiene su correo. No cambia su etapa. Pide también `clientes:escribir`.

| Campo | Valores |
|---|---|
| `etapa` | `new` (nuevo), `contacted` (contactado), `qualified` (calificado), `proposal` (propuesta), `negotiation` (negociación), `won` (ganado) o `lost` (perdido) |
| `motivo` | Obligatorio al pasarlo a `lost`: «Precio», «No respondió», «Eligió a otro», «No era el momento», «No encaja con lo que hacemos» u «Otro» |
| `fuente` | `instagram`, `facebook`, `tiktok`, `whatsapp`, `web`, `google`, `referral`, `ads`, `event`, `email` u `other` |
| `valor`, `moneda` | Lo que vale la venta |
| `probabilidad` | De 0 a 100. Si no, la de su etapa |
| `interes`, `notas` | Qué le interesa y notas |
| `proximo_paso`, `nota_proximo` | Cuándo volver a contactarlo y qué hacer |
| `marca`, `campana` | Por cuál llegó: id o nombre |

También `correo`, `telefono` y `web`.

### Catálogo

- `ver_catalogo`: filtra con `buscar` y `categoria`. Los `archivados` solo salen si los pides.
- `crear_servicios`: parámetro `servicios`, de 1 a 50. No repite uno con el mismo nombre.
- `editar_servicio`: `servicio` y `cambios`. Los documentos que ya lo llevan no cambian.

| Campo | Qué es |
|---|---|
| `nombre` | Obligatorio al crear. Hasta 120 |
| `descripcion` | Lo que incluye. Sale debajo de su línea en los documentos |
| `precio`, `moneda` | El precio y su moneda. Por defecto, la del negocio |
| `categoria` | Su grupo, en texto libre |
| `unidad` | `fijo` (precio fijo), `hora`, `dia`, `mes`, `año`, `pieza`, `pagina` o `sesion` |
| `con_impuesto` | Si lleva impuesto: al ponerlo en un documento sin impuesto, se añade el del negocio |
| `archivado` | No se ofrece al facturar |

Su foto se sube con `subir_archivo` y `para` en `servicio`.

### Documentos

- `ver_documentos`: filtra por `tipo` (`factura`, `cotizacion`, `propuesta` o `recibo`), `estado`, `cliente`, `desde` y `hasta`.
- `ver_documento`: parámetro `documento`. Todo: cliente, líneas, totales y cobros.
- `crear_documento`: crea un **borrador**, con los datos del negocio, la forma de cobro por defecto y los días de vencimiento de Mi negocio.
- `editar_documento`: `documento` y `cambios`. Solo mientras sigue en borrador.
- `emitir_documento`: `documento`. Supabase le pone su número (`FAC-2026-0001`, `COT-…`, `PRO-…`) y desde ahí **no se cambia**. Hazlo solo cuando el dueño lo pida. No se lo envía al cliente: eso lo hace el dueño desde la app.

Los estados (`estado`) que puedes filtrar: `draft` (borrador), `sent` (enviada), `viewed` (vista), `accepted` (aceptada), `declined` (rechazada), `expired` (cotización vencida), `void` (anulada), `pending` (factura pendiente), `partial` (con un cobro), `paid` (pagada), `overdue` (vencida sin pagar) e `issued` (recibo).

| Campo | Qué es |
|---|---|
| `tipo` | `factura`, `cotizacion` o `propuesta`. Obligatorio al crear |
| `cliente` | Obligatorio al crear |
| `lineas` | De 1 a 100, en orden. Cada una con `servicio` (del catálogo: pone nombre, detalle, precio, unidad y foto) o con `concepto`, y `detalle`, `cantidad` (por defecto, 1) y `precio` por unidad |
| `moneda` | Por defecto, la del cliente o la del negocio |
| `fecha` | Por defecto, hoy |
| `vence` | Facturas. Por defecto, los días de Mi negocio |
| `valida_hasta` | Cotizaciones y propuestas |
| `descuento` | `tipo` (`porcentaje` o `importe`) y `valor`. Por ejemplo, `{ "tipo": "porcentaje", "valor": 10 }` |
| `impuesto` | `nombre` y `tasa` en %: `{ "nombre": "IVA", "tasa": 16 }`. Si no lo dices, el de Mi negocio cuando está puesto que se añada solo |
| `sin_impuesto` | `true` para que no lleve ninguno |
| `retencion` | Lo que retiene el cliente: `tasa` en % y `sobre` qué (`base` o `impuesto`). Por ejemplo, `{ "tasa": 75, "sobre": "impuesto" }` |
| `envio` | Gastos de envío |
| `notas`, `titulo` | Notas al pie; el título, en las propuestas |
| `proyecto`, `espacio` | A qué van. El espacio pone sus datos fiscales si el cliente factura con varias empresas |

El total sale así: líneas menos descuento es la base; más impuesto, menos retención, más envío. Es la misma cuenta que hacen las apps.

Para emitir hace falta un cliente, una línea con concepto y, en una factura, un total mayor que cero.

### Cobros

`apuntar_cobro` apunta un cobro en una factura **emitida**, como «Registrar pago» en las apps.

| Campo | Qué es |
|---|---|
| `documento` | La factura |
| `importe` | En la moneda de la factura, mayor que cero |
| `fecha` | Por defecto, hoy |
| `forma` | Zelle, Pago Móvil, Transferencia… Por defecto, la de la factura |
| `nota` | La referencia, por ejemplo |
| `tasa`, `fuente_tasa` | Si la factura no está en la moneda principal, la tasa del día y de dónde sale (BCV, Binance…) |
| `recibo` | `true` para crear también su recibo numerado |
| `confirmado` | `true` si el dueño confirmó un cobro mayor que el saldo |

### Borrar en Ventas

`borrar`: `tipo` (`cliente`, `lead`, `servicio` o `documento`), `id` y `confirmado` en `true`. Solo cuando el dueño lo pide y lo confirma. Un cliente con documentos no se borra, ni un documento emitido. Pide también el permiso de escribir esa parte.

## Cómo trabajar

### Planificar un mes

1. `ver_negocio`: el tono, los pilares, la cadencia y las campañas de cada marca.
2. `ver_calendario` con las fechas del mes: qué hay ya, para no repetir días ni ideas.
3. Si falta una marca, `crear_marcas`. Si está a medias, `editar_marca`. No inventes tono ni público: pregunta.
   Si el mes va dentro de una campaña que no existe, pregunta y créala con `crear_campanas`; luego nómbrala en cada publicación.
4. Prepara la propuesta respetando la cadencia. Reparte los papeles del embudo: casi todo atracción y autoridad, algo de conversión y de comunidad.
5. Enseña la lista (fecha, marca, título, formato y papel) y espera el visto bueno.
6. `crear_publicaciones` con todo el lote.
7. Da el resumen con los ids.

Una carga de ejemplo:

```json
{
  "publicaciones": [
    {
      "marca": "Mi marca",
      "titulo": "Tres gastos hormiga",
      "fecha": "2027-01-12",
      "hora": "18:30",
      "formato": "reel",
      "papel": "atraccion",
      "categoria": "Educativo",
      "estado": "guion",
      "guion": "0-3 s: ¿En qué se te va el dinero? 3-20 s: los tres ejemplos. 20-30 s: cierre con la app.",
      "copy": "El café no es el problema. Lo son estos tres.",
      "notas": "Grabar en vertical, con subtítulos."
    }
  ]
}
```

### Preparar una factura

1. `ver_cliente`: comprueba que es él y mira lo que tiene pendiente. Si no existe, pregunta antes de crearlo.
2. `ver_catalogo`: usa los servicios que ya hay, con su precio. No inventes precios.
3. `crear_documento` con sus líneas. Enseña el total, el impuesto y el vencimiento que salen, y espera el visto bueno.
4. Si hay que cambiar algo, `editar_documento`.
5. `emitir_documento` solo cuando el dueño diga que la emitas. Da el número.
6. Cuando cobre, `apuntar_cobro`, con `recibo` si lo pide.

### Si algo sale mal

- **Error de una herramienta:** la respuesta trae `isError: true` y un texto en español que dice qué corregir. Léelo, corrige y repite.
- **La carga no responde:** no la repitas a ciegas. Mira `ver_calendario` en esas fechas. Si las publicaciones están, se cargaron.
- **«Está en Diseño…»:** ya la está trabajando el estudio. Dile al dueño qué cambiarías y deja que lo haga él.
- **Dirección que no vale (`404`):** se cambió o se revocó. Pide la nueva. No pruebes otras.

### Cambios a la vez

Si el dueño está editando la misma publicación en su ordenador o en su teléfono, gana lo último que se guarde. Antes de editar, léela con `ver_publicacion` y manda solo lo que cambia.

### Cuándo lo ve el dueño

Lo que cargas queda en la base al momento. El ordenador lo trae al abrir la app, al volver a su ventana o cada 3 minutos. El teléfono, al abrir la app.

# Parte 2. La API

Sirve para lo mismo y para más cosas: campañas, resultados y, con permiso, programar.

## Conectarse

1. El dueño crea la llave en **Negocio › Mi negocio › Conexiones › Conexiones MCP y API › Nueva conexión**, con el nombre de la aplicación y lo que puede hacer. Se enseña una sola vez y empieza por `nk_`.
2. La llave va en la cabecera de cada petición:

```bash
curl "https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-api/v1" \
  -H "Authorization: Bearer nk_…"
```

Esa petición responde con el nombre de la llave y sus permisos. Hazla primero: te dice qué puedes hacer.

Llámala siempre desde un servidor o una terminal. Desde el navegador de una página web no funciona, a propósito: la llave quedaría a la vista.

## Permisos

| Permiso | Qué deja hacer |
|---|---|
| `marcas:leer` | Ver las marcas |
| `marcas:escribir` | Crearlas y cambiarlas |
| `campanas:leer` | Ver las campañas |
| `campanas:escribir` | Crearlas y cambiarlas |
| `publicaciones:leer` | Ver el calendario, los textos y los resultados |
| `publicaciones:escribir` | Crear y cambiar publicaciones en `idea`, `guion` o `diseno` |
| `publicaciones:publicar` | Además, pasarlas a `aprobado`, `programado` o `publicado`, y cambiar las que ya lo están |
| `resultados:escribir` | Apuntar `resultados` y el `enlace` de una publicación |

Al crear la llave hay conjuntos listos: «Solo leer», «Cargar el calendario», «Publicar y medir» y «Elegir los permisos». Si te falta uno (`403`), pídeselo al dueño: los permisos no se cambian, se crea otra llave.

Puede haber hasta 20 llaves activas. Cada una se revoca sin tocar las demás y deja de entrar al momento.

## Direcciones

Todas empiezan por `https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-api`.

| Petición | Qué hace |
|---|---|
| `GET /v1` | Quién es la llave y qué puede |
| `GET /v1/marcas`, `/v1/campanas` o `/v1/publicaciones` | La lista, por páginas |
| `GET /v1/publicaciones/{id}` | Una (igual con marcas y campañas) |
| `POST /v1/publicaciones` | Crear una o, si mandas una lista, hasta 60 |
| `PATCH /v1/publicaciones/{id}` | Cambiar solo los campos que mandes |

La API no borra nada. Eso se hace en el escritorio.

### Filtros de las listas

- En las tres: `cambiadas_desde` (fecha y hora ISO), `limite` (de 1 a 200; 50 si no lo dices) y `cursor`.
- En campañas y publicaciones: `marca` (id) y `estado`.
- En publicaciones: `campana` (id), `desde` y `hasta`.

La respuesta trae `datos` y `siguiente`. Si `siguiente` no es nulo, pide la página que sigue con `cursor=<ese valor>` y los mismos filtros. Un filtro que no existe da error, no se ignora.

## Campos

Todo lleva `id`, `creada` y `cambiada`, que solo se leen. Con asterisco, los obligatorios al crear. Aquí las marcas y las campañas se nombran por su **id**, no por su nombre.

**Marcas:** `nombre`\*, `usuario`, `sector`, `tono`, `publico`, `pilares` (lista), `hashtags`, `cadencia`, `seguidores`, `llamada_a_la_accion`, `enlace`, `tipografia`, `pautas` y `colores` (`principal`, `secundario`, `acento`).

**Campañas:** `nombre`\*, `marca`\*, `estado` (`planificada`, `en_marcha`, `terminada`), `desde`, `hasta`, `objetivo` (lo que se quiere conseguir, en texto), `tipo` (`reconocimiento`, `trafico`, `interaccion`, `clientes_potenciales`, `app`, `ventas`), `enlace`, `presupuesto`, `gastado`, `moneda` (`USD`, `EUR`, `USDT`, `VES`), `leads_esperados` y `notas`.

**Publicaciones:** `titulo`\*, `marca`\*, `fecha`\*, `hora`, `formato`, `papel`, `categoria`, `estado` (`idea`, `guion`, `diseno`, `aprobado`, `programado`, `publicado`), `campana`, `pilar`, `guion`, `copy`, `copy_facebook`, `hashtags`, `notas`, `enlace` (la publicación ya en la red) y `resultados` (`alcance`, `me_gusta`, `comentarios`, `guardados`, `compartidos`, `clics`, `seguidores`). Los valores de `formato`, `papel` y `categoria` son los mismos que en el conector.

La API es más estricta que el conector: un texto demasiado largo, un valor que no existe o un campo desconocido dan error `422` con el motivo, no se corrigen solos.

## Crear sin duplicar

Manda una `referencia` tuya (hasta 80 caracteres) en cada cosa que crees. Si la petición se corta y la repites con la misma llave y la misma referencia, recibes la que ya existía.

```bash
curl -X POST "https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-api/v1/publicaciones" \
  -H "Authorization: Bearer nk_…" -H "content-type: application/json" \
  -d '{"referencia":"enero-01","titulo":"Tres gastos hormiga","marca":"mbrd_…","fecha":"2027-01-12","hora":"18:30","formato":"reel"}'
```

Responde `201` si la creó y `200` si ya estaba. Una lista es todo o nada.

Apuntar los resultados de una que ya salió:

```bash
curl -X PATCH "https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-api/v1/publicaciones/mpst_…" \
  -H "Authorization: Bearer nk_…" -H "content-type: application/json" \
  -d '{"enlace":"https://www.instagram.com/p/…","resultados":{"alcance":5200,"me_gusta":310,"guardados":42}}'
```

Los resultados que mandas se añaden a los que había: lo que no mandes se queda como estaba.

## Errores

```json
{ "error": { "codigo": "no_valido", "mensaje": "…", "campos": { "fecha": "Tiene que ser una fecha AAAA-MM-DD." } } }
```

| Código HTTP | Qué pasó | Qué hacer |
|---|---|---|
| `400` | El cuerpo no es JSON | Corrige el formato |
| `401` | Falta la llave, no existe o se revocó | Pide otra. No insistas |
| `403` | A la llave le falta ese permiso | Dile al dueño cuál falta |
| `404` | No existe esa dirección o ese id | Revisa el id |
| `405` | Ese método no se puede usar ahí | Mira la tabla de direcciones |
| `409` | Cambió mientras la editabas, o esa `referencia` ya se usó y se quitó | Vuelve a leerla, o usa otra referencia |
| `413` | Más de 1 MB en una petición | Divide el lote |
| `422` | Algún campo o filtro no vale | Lee `campos`, corrige y repite |
| `429` | Más de 120 peticiones en un minuto | Espera lo que diga `retry-after` |
| `500` | Fallo del servidor | Repite una vez, con la misma `referencia` |

Cada respuesta dice cuántas peticiones te quedan ese minuto en `x-ratelimit-remaining`.

# Parte 3. Lo que no existe todavía

No lo prometas ni lo intentes:

- **Publicar solo en Instagram o Facebook.** Pasar algo a `programado` o `publicado` cambia su etapa en el calendario, pero nadie lo sube a la red. Falta la conexión con Meta.
- **Traer los resultados solos.** Se apuntan a mano o por la API.
- **Entrar con OAuth** para aplicaciones de terceros. De momento, solo llaves.
- **Avisos automáticos (webhooks)** cuando algo cambia. Usa `cambiadas_desde` cada cierto tiempo.
- **Subir imágenes o vídeos por la API.** Solo el conector acepta archivos.
- **Los anuncios de una campaña** (presupuesto, gasto y clics de cada uno). Se ven y se cambian solo en las apps del estudio, en el escritorio y en el teléfono.
- **Borrar por la API.**

# Parte 4. El conector de cada cliente

Aparte de este hay otro conector, `portal-mcp`, para el calendario de **un cliente** en su portal. No los mezcles: cada portal tiene su propia dirección, se crea en **Crecer › Portal de clientes** y solo ve el calendario de ese cliente.

Se conecta igual y tiene seis herramientas: `ver_portal`, `ver_calendario`, `ver_publicacion`, `crear_publicaciones`, `editar_publicacion` y `borrar_publicacion`. Cambian los valores:

| | `negocio-mcp` (marcas del estudio) | `portal-mcp` (un cliente) |
|---|---|---|
| Primera herramienta | `ver_negocio` | `ver_portal` |
| Etapas en las que puedes tocar | `idea` y `guion` | `idea` y `production` |
| Formatos | `reel`, `carrusel`, `imagen`, `historia`, `video` | `post`, `carrusel`, `reel`, `historia`, `video`, `articulo`, `otro` |
| Redes | No se eligen | `redes`: una lista |
| Embudo | `papel` | `embudo` |
| Calendario por defecto | 45 días | 60 días |

Lo que creas ahí no lo ve el cliente hasta que el estudio lo manda a revisar.

# Parte 5. Para quien lo mantiene

- Código: `supabase/functions/negocio-mcp/index.ts` y `supabase/functions/negocio-api/index.ts`. Se despliegan con `verify_jwt` apagado, porque cada una comprueba su propia llave.
- Las llaves: `supabase/migrations/20261211150000_negocio_mcp.sql` y `supabase/migrations/20261211200000_negocio_api_keys.sql`. En la base solo queda su huella.
- Las pruebas, sin red y sin tocar datos:

```bash
node --experimental-strip-types supabase/functions/negocio-mcp/prueba.mjs
node --experimental-strip-types supabase/functions/negocio-api/prueba.mjs
```

- Esas pruebas también leen esta guía: si una herramienta, un campo o un permiso cambia y aquí no, fallan.
- La guía corta solo de la API está en `docs/api-negocio.md`.
