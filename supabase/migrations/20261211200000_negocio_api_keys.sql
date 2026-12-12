-- F12 — API de Negocio: llaves por integración para otras aplicaciones (la función negocio-api).
--
-- Cada llave tiene nombre y permisos concretos, se ve una sola vez (aquí queda su huella) y se puede
-- revocar sin tocar las demás. La crea, la mira y la revoca el escritorio con la sesión del estudio
-- (Mi negocio › Conexiones); la función la comprueba con la clave de servicio, que además cuenta
-- las peticiones de cada minuto.

create table if not exists private.negocio_api_keys (
  id uuid primary key default gen_random_uuid(),
  name text not null check (char_length(name) between 1 and 60),
  -- El principio de la llave, para reconocerla en la lista.
  prefix text not null,
  token_hash text not null unique,
  scopes text[] not null check (
    cardinality(scopes) > 0
    and scopes <@ array['marcas:leer', 'marcas:escribir', 'campanas:leer', 'campanas:escribir', 'publicaciones:leer', 'publicaciones:escribir', 'publicaciones:publicar', 'resultados:escribir']
  ),
  created_at timestamptz not null default now(),
  last_used_at timestamptz,
  revoked_at timestamptz,
  window_start timestamptz not null default now(),
  window_count integer not null default 0
);

-- Nadie la lee directamente: solo las funciones de abajo.
alter table private.negocio_api_keys enable row level security;
revoke all on private.negocio_api_keys from public, anon, authenticated, service_role;

create or replace function public.negocio_api_issue(p_name text, p_scopes text[]) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  t text := 'nk_' || translate(encode(extensions.gen_random_bytes(32), 'base64'), '+/=', '-_');
  v_id uuid;
begin
  if not (select private.is_admin()) then
    raise exception 'Acceso restringido al estudio.' using errcode = '42501';
  end if;
  if char_length(btrim(coalesce(p_name, ''))) = 0 then
    raise exception 'Ponle un nombre a la llave.' using errcode = '22023';
  end if;
  if coalesce(cardinality(p_scopes), 0) = 0 then
    raise exception 'Elige al menos un permiso.' using errcode = '22023';
  end if;
  if (select count(*) from private.negocio_api_keys where revoked_at is null) >= 20 then
    raise exception 'Ya hay 20 llaves activas: revoca alguna.' using errcode = '22023';
  end if;
  insert into private.negocio_api_keys (name, prefix, token_hash, scopes)
  values (left(btrim(p_name), 60), left(t, 8), encode(extensions.digest(t, 'sha256'), 'hex'), (select array_agg(distinct x) from unnest(p_scopes) x))
  returning id into v_id;
  return jsonb_build_object('id', v_id, 'token', t);
end $$;

create or replace function public.negocio_api_list() returns jsonb
language plpgsql stable security definer set search_path = '' as $$
begin
  if not (select private.is_admin()) then
    raise exception 'Acceso restringido al estudio.' using errcode = '42501';
  end if;
  return coalesce((
    select jsonb_agg(jsonb_build_object('id', k.id, 'name', k.name, 'prefix', k.prefix, 'scopes', k.scopes, 'created_at', k.created_at, 'last_used_at', k.last_used_at) order by k.created_at desc)
    from private.negocio_api_keys k where k.revoked_at is null
  ), '[]'::jsonb);
end $$;

create or replace function public.negocio_api_revoke(p_id uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if not (select private.is_admin()) then
    raise exception 'Acceso restringido al estudio.' using errcode = '42501';
  end if;
  update private.negocio_api_keys set revoked_at = now() where id = p_id and revoked_at is null;
  return found;
end $$;

-- La comprueba negocio-api (clave de servicio): quién es, qué puede y cuántas peticiones le quedan
-- este minuto (120). Nada si no existe o se revocó.
create or replace function public.negocio_api_check(p_token text) returns jsonb
language sql security definer set search_path = '' as $$
  update private.negocio_api_keys k set
    last_used_at = now(),
    window_start = case when k.window_start <= now() - interval '1 minute' then now() else k.window_start end,
    window_count = case when k.window_start <= now() - interval '1 minute' then 1 else k.window_count + 1 end
  where k.token_hash = encode(extensions.digest(p_token, 'sha256'), 'hex') and k.revoked_at is null
  returning jsonb_build_object(
    'id', k.id, 'name', k.name, 'scopes', k.scopes, 'limit', 120, 'remaining', greatest(0, 120 - k.window_count),
    'limited', k.window_count > 120, 'retry_after', greatest(1, ceil(extract(epoch from k.window_start + interval '1 minute' - now()))::int)
  );
$$;

revoke all on function public.negocio_api_issue(text, text[]), public.negocio_api_list(), public.negocio_api_revoke(uuid), public.negocio_api_check(text) from public, anon, authenticated;
grant execute on function public.negocio_api_issue(text, text[]), public.negocio_api_list(), public.negocio_api_revoke(uuid) to authenticated;
grant execute on function public.negocio_api_check(text) to service_role;
