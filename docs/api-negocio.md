# API de Negocio

Deja que otra aplicación lea y escriba tus marcas, tus campañas y tus publicaciones. Todo lo que
entra por aquí aparece en el escritorio y en el teléfono en la siguiente sincronización.

## La llave

1. En el escritorio o el teléfono: **Negocio › Mi negocio › Conexiones › Conexiones MCP y API › Nueva conexión**. La misma llave sirve también para el conector MCP.
2. Ponle el nombre de la aplicación y elige qué puede hacer.
3. Cópiala en ese momento: no se vuelve a enseñar. En la base solo queda su huella.

Crea una llave por aplicación. Si una se filtra o deja de hacer falta, se revoca sin tocar las demás
y deja de entrar al momento. Puede haber hasta 20 activas.

La llave va en la cabecera de cada petición, siempre desde un servidor (la API no acepta peticiones
hechas desde el navegador de otra página, para que nadie ponga la llave a la vista):

```
curl https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-api/v1 \
  -H "Authorization: Bearer nk_…"
```

Esa primera petición responde con el nombre de la llave y sus permisos: sirve para probarla.

## Permisos

| Permiso | Qué deja hacer |
|---|---|
| `marcas:leer` | Ver las marcas |
| `marcas:escribir` | Crear y cambiar marcas |
| `campanas:leer` | Ver las campañas |
| `campanas:escribir` | Crear y cambiar campañas |
| `publicaciones:leer` | Ver el calendario, los textos y los resultados |
| `publicaciones:escribir` | Crear y cambiar publicaciones en `idea`, `guion` o `diseno` |
| `publicaciones:publicar` | Además, pasarlas a `aprobado`, `programado` o `publicado`, y cambiar las que ya lo están |
| `resultados:escribir` | Apuntar `resultados` y el `enlace` de una publicación |

## Direcciones

| Petición | Qué hace |
|---|---|
| `GET /v1` | Quién es la llave y qué puede |
| `GET /v1/marcas`, `/v1/campanas`, `/v1/publicaciones` | La lista, por páginas |
| `GET /v1/publicaciones/{id}` | Una (igual con marcas y campañas) |
| `POST /v1/publicaciones` | Crear una, o hasta 60 si mandas una lista |
| `PATCH /v1/publicaciones/{id}` | Cambiar solo los campos que mandes |

La API no borra. Eso se hace en el escritorio.

### Filtros de las listas

- En las tres: `cambiadas_desde` (fecha y hora ISO), `limite` (de 1 a 200; 50 si no lo dices) y `cursor`.
- En campañas y publicaciones: `marca` (id) y `estado`.
- En publicaciones: `campana` (id), `desde` y `hasta` (`AAAA-MM-DD`).

La respuesta trae `datos` y `siguiente`. Si `siguiente` no es nulo, pide la página que sigue con
`cursor=<ese valor>` y los mismos filtros.

## Campos

Las tres llevan `id`, `creada` y `cambiada`, que solo se leen. Con asterisco, los que hacen falta al crear.

**Marcas:** `nombre`*, `usuario`, `sector`, `tono`, `publico`, `pilares` (lista de textos), `hashtags`,
`cadencia` (publicaciones por semana), `seguidores`, `llamada_a_la_accion`, `enlace`, `tipografia`,
`pautas`, `colores` (`{ principal, secundario, acento }` en hexadecimal).

**Campañas:** `nombre`*, `marca`* (id), `estado` (`planificada`, `en_marcha`, `pausada`, `terminada`), `plataforma` (`meta`, `google`, `tiktok`, `linkedin`, `organica`, `otra`), `tipo_campana` (`pago`, `organica`, `mixta`, `lanzamiento`, `siempre_activa`, `testing`), `desde`,
`hasta`, `objetivo` (lo que quieres conseguir, en texto), `tipo` (`reconocimiento`, `trafico`,
`interaccion`, `clientes_potenciales`, `app`, `ventas`), `enlace`, `presupuesto`, `tipo_presupuesto` (`diario`, `total`), `gastado`, `moneda`
(`USD`, `EUR`, `USDT`, `VES`), `leads_esperados`, `entrega`, `periodo_desde`, `periodo_hasta`, `atribucion`, `metricas`, `anuncios`, `mensual`, `notas`.

**Publicaciones:** `titulo`*, `marca`* (id), `fecha`*, `hora` (`HH:MM`), `formato` (`reel`, `carrusel`,
`imagen`, `historia`, `video`), `papel` (`atraccion`, `autoridad`, `conversion`, `comunidad`),
`categoria`, `estado` (`idea`, `guion`, `diseno`, `aprobado`, `programado`, `publicado`), `campana` (id),
`pilar`, `guion`, `copy`, `copy_facebook`, `hashtags`, `notas`, `enlace` y `resultados`
(`{ alcance, me_gusta, comentarios, guardados, compartidos, clics, seguidores }`).

## Crear sin duplicar

Manda una `referencia` tuya (hasta 80 caracteres) en cada cosa que crees. Si la petición se corta y la
repites con la misma llave y la misma referencia, recibes la que ya existía en lugar de otra igual.

```
curl -X POST https://zblcnysojrogwbflived.supabase.co/functions/v1/negocio-api/v1/publicaciones \
  -H "Authorization: Bearer nk_…" -H "content-type: application/json" \
  -d '{ "referencia": "post-481", "titulo": "Tres gastos hormiga", "marca": "mbrd_…", "fecha": "2027-01-12", "hora": "18:30", "formato": "reel" }'
```

Responde `201` si la creó y `200` si ya estaba. Cuando mandas una lista es todo o nada: si una falla no
se crea ninguna, y `campos` dice qué corregir en cada posición.

## Errores

Todos tienen la misma forma:

```json
{ "error": { "codigo": "no_valido", "mensaje": "…", "campos": { "fecha": "Tiene que ser una fecha AAAA-MM-DD." } } }
```

| Código HTTP | Qué pasó |
|---|---|
| `400` | El cuerpo no es JSON |
| `401` | Falta la llave, no existe o se revocó |
| `403` | A la llave le falta ese permiso |
| `404` | No existe esa dirección o ese id |
| `405` | Ese método no se puede usar ahí |
| `409` | Cambió mientras la editabas (vuelve a leerla), o esa `referencia` ya se usó y se quitó |
| `413` | Más de 1 MB en una petición |
| `422` | Algún campo o filtro no vale: mira `campos` |
| `429` | Más de 120 peticiones en un minuto: espera lo que diga `retry-after` |

Cada respuesta dice cuántas peticiones te quedan ese minuto en `x-ratelimit-remaining`.

## Para quien mantiene esto

- La función: `supabase/functions/negocio-api/index.ts`. Sus pruebas, sin red: `node --experimental-strip-types supabase/functions/negocio-api/prueba.mjs`.
- Las llaves: `supabase/migrations/20261211200000_negocio_api_keys.sql`.
- Los permisos están también en `desktop/crates/schwarck-core/src/api_keys.rs`; una prueba avisa si dejan de coincidir.
- Se despliega con `verify_jwt` apagado, porque la función comprueba su propia llave.
