-- Papelera del portal para el conector MCP (15 de diciembre de 2026).
--
-- En los portales, quitar algo lo borra de verdad: ni la web ni el teléfono miran `deleted_at`. El
-- dueño quiere que lo que quite una conexión se pueda recuperar, así que el conector no borra: llama
-- a esta función, que guarda la fila entera en `private.portal_papelera` y luego la quita, en la
-- misma transacción. Los archivos del almacén no se tocan.
--
-- Solo la usa la llave del servidor, y solo con las tablas de la lista: nunca lo que envía un cliente
-- (`portal_submissions`), ni sus accesos, ni un portal entero. Si el dueño borra un portal, lo que
-- hubiera suyo aquí se va con él.
--
-- Para recuperar algo (cambiando la tabla y el número de la papelera). `notify` va en false para que
-- al cliente no le llegue otra vez el aviso:
--   insert into public.portal_tasks
--   select (jsonb_populate_record(null::public.portal_tasks, fila || '{"notify": false}')).*
--   from private.portal_papelera where id = 1;

create table if not exists private.portal_papelera (
  id bigint generated always as identity primary key,
  tabla text not null,
  fila_id uuid not null,
  client_id uuid not null references public.portal_clients (id) on delete cascade,
  fila jsonb not null,
  conexion text not null default '' check (char_length(conexion) <= 120),
  quitado_at timestamptz not null default now()
);
create index if not exists portal_papelera_client_idx on private.portal_papelera (client_id, quitado_at desc);
alter table private.portal_papelera enable row level security;
revoke all on private.portal_papelera from public, anon, authenticated;

create or replace function public.portal_conector_quitar(p_tabla text, p_id uuid, p_client uuid, p_conexion text default '')
returns boolean
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_fila jsonb;
begin
  if coalesce(auth.jwt() ->> 'role', '') <> 'service_role' then
    raise exception 'Solo el conector del servidor puede usar esto.' using errcode = '42501';
  end if;
  if not (p_tabla = any (array[
    'portal_tasks', 'portal_posts', 'portal_work', 'portal_resources', 'portal_meetings',
    'portal_content', 'portal_leads', 'portal_comments'
  ])) then
    raise exception 'Eso no se quita desde el conector: %', p_tabla using errcode = '42501';
  end if;
  execute format('delete from public.%I as t where t.id = $1 and t.client_id = $2 returning to_jsonb(t)', p_tabla)
    into v_fila using p_id, p_client;
  if v_fila is null then
    return false;
  end if;
  insert into private.portal_papelera (tabla, fila_id, client_id, fila, conexion)
  values (p_tabla, p_id, p_client, v_fila, left(coalesce(p_conexion, ''), 120));
  return true;
end $$;

revoke all on function public.portal_conector_quitar(text, uuid, uuid, text) from public, anon, authenticated;
grant execute on function public.portal_conector_quitar(text, uuid, uuid, text) to service_role;
