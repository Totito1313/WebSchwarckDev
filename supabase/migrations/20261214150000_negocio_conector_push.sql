-- El conector MCP escribe Ventas por la misma vía que las apps (14 de diciembre de 2026).
--
-- Las apps guardan clientes, leads, catálogo, documentos y cobros con `public.crm_sync_push`, que
-- además numera los documentos al emitirlos (FAC-2026-0001) y no deja cambiar lo que el cliente ya
-- aceptó. Esa función solo admite la sesión del estudio (`private.is_admin()`), y el conector entra
-- con la llave del servidor. Esta envoltura la abre solo para la llave del servidor (`service_role`):
-- dentro de su propia transacción se presenta como el estudio y llama a `crm_sync_push` tal cual.
-- No cambia `private.is_admin()` ni ninguna otra regla de acceso.

create or replace function public.negocio_conector_push(p_ops jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_claims jsonb;
begin
  if coalesce(auth.jwt() ->> 'role', '') <> 'service_role' then
    raise exception 'Solo el conector del servidor puede usar esto.' using errcode = '42501';
  end if;
  -- Solo para esta transacción: `crm_sync_push` comprueba que es el estudio. `auth.jwt()` lee
  -- primero `request.jwt.claim` (la forma antigua) y luego `request.jwt.claims`: se dejan las dos.
  v_claims := coalesce(auth.jwt(), '{}'::jsonb);
  perform set_config('request.jwt.claim', '', true);
  perform set_config('request.jwt.claims', jsonb_set(v_claims, '{app_metadata}', '{"role": "admin"}'::jsonb, true)::text, true);
  return public.crm_sync_push(p_ops);
end $$;

revoke all on function public.negocio_conector_push(jsonb) from public, anon, authenticated;
grant execute on function public.negocio_conector_push(jsonb) to service_role;
