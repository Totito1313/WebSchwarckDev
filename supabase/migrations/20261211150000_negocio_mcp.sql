-- F11 — MCP de Negocio: el calendario de las marcas del estudio para Claude.
--
-- Una sola dirección secreta para el estudio (como la de cada portal en portal-mcp): solo se guarda
-- la huella del secreto. El escritorio la crea, la mira y la revoca con la sesión del estudio
-- (Crecer › Marketing › «Conectar Claude»); la función negocio-mcp la comprueba con la clave de
-- servicio. Lo que Claude carga entra en crm_posts como «Idea» o «Guion» y llega al escritorio y
-- al teléfono en la siguiente sincronización.

create table if not exists private.negocio_mcp_keys (
  id smallint primary key default 1 check (id = 1),
  token_hash text not null unique,
  created_at timestamptz not null default now(),
  last_used_at timestamptz
);

create or replace function public.negocio_mcp_issue() returns text
language plpgsql security definer set search_path = '' as $$
declare
  t text := translate(encode(extensions.gen_random_bytes(32), 'base64'), '+/=', '-_');
begin
  if not (select private.is_admin()) then
    raise exception 'Acceso restringido al estudio.' using errcode = '42501';
  end if;
  insert into private.negocio_mcp_keys (id, token_hash) values (1, encode(extensions.digest(t, 'sha256'), 'hex'))
  on conflict (id) do update set token_hash = excluded.token_hash, created_at = now(), last_used_at = null;
  return t;
end $$;

create or replace function public.negocio_mcp_status() returns jsonb
language plpgsql stable security definer set search_path = '' as $$
begin
  if not (select private.is_admin()) then
    raise exception 'Acceso restringido al estudio.' using errcode = '42501';
  end if;
  return (select jsonb_build_object('active', true, 'created_at', k.created_at, 'last_used_at', k.last_used_at) from private.negocio_mcp_keys k where k.id = 1);
end $$;

create or replace function public.negocio_mcp_revoke() returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not (select private.is_admin()) then
    raise exception 'Acceso restringido al estudio.' using errcode = '42501';
  end if;
  delete from private.negocio_mcp_keys where id = 1;
end $$;

-- La comprueba la función negocio-mcp (clave de servicio) y apunta cuándo se usó.
create or replace function public.negocio_mcp_check(token text) returns boolean
language sql security definer set search_path = '' as $$
  with k as (
    update private.negocio_mcp_keys set last_used_at = now()
    where token_hash = encode(extensions.digest(token, 'sha256'), 'hex')
    returning 1
  )
  select exists (select 1 from k);
$$;

revoke all on function public.negocio_mcp_issue(), public.negocio_mcp_status(), public.negocio_mcp_revoke(), public.negocio_mcp_check(text) from public, anon;
grant execute on function public.negocio_mcp_issue(), public.negocio_mcp_status(), public.negocio_mcp_revoke() to authenticated, service_role;
revoke execute on function public.negocio_mcp_check(text) from authenticated;
grant execute on function public.negocio_mcp_check(text) to service_role;
