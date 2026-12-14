-- Conexiones con permisos para toda la app (14 de diciembre de 2026).
--
-- Cada IA o aplicación entra con su llave `nk_…` (`private.negocio_api_keys`), creada en
-- Mi negocio › Conexiones con lo que puede tocar. La misma llave vale para el conector de IA
-- (`negocio-mcp`) y para la API (`negocio-api`). Hasta ahora solo admitía los permisos de
-- Marketing; aquí se abren los de las demás partes, para que el conector las vaya usando:
--
--   Marketing:  marcas, campanas, publicaciones (leer, escribir y publicar) y resultados:escribir
--   Ventas:     clientes, leads, catalogo y documentos (leer y escribir), documentos:emitir y cobros:escribir
--   Trabajo:    trabajo y paginas (leer y escribir)
--   Dinero:     gastos (leer y escribir)
--   Negocio:    espacios, ajustes y archivos (leer y escribir)
--   Portal:     portal (leer y escribir)
--   Y `borrar`: quitar lo que el dueño pida (siempre con baja suave, que se puede recuperar).
--
-- Solo cambia la lista de permisos admitidos: las llaves que ya existen siguen igual.

alter table private.negocio_api_keys drop constraint if exists negocio_api_keys_scopes_check;

alter table private.negocio_api_keys add constraint negocio_api_keys_scopes_check check (
  cardinality(scopes) > 0
  and scopes <@ array[
    'marcas:leer', 'marcas:escribir', 'campanas:leer', 'campanas:escribir',
    'publicaciones:leer', 'publicaciones:escribir', 'publicaciones:publicar', 'resultados:escribir',
    'clientes:leer', 'clientes:escribir', 'leads:leer', 'leads:escribir',
    'catalogo:leer', 'catalogo:escribir', 'documentos:leer', 'documentos:escribir',
    'documentos:emitir', 'cobros:escribir',
    'trabajo:leer', 'trabajo:escribir', 'paginas:leer', 'paginas:escribir',
    'gastos:leer', 'gastos:escribir',
    'espacios:leer', 'espacios:escribir', 'ajustes:leer', 'ajustes:escribir',
    'archivos:leer', 'archivos:escribir', 'portal:leer', 'portal:escribir',
    'borrar'
  ]::text[]
);
