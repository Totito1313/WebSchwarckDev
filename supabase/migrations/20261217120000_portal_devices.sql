-- Teléfonos que reciben avisos al instante (17 de diciembre de 2026).
--
-- Cada app instalada se apunta con el registro que le da Firebase. La función `portal` los usa
-- para avisar al momento, igual que ya hacía con los navegadores (`portal_push`).
--
-- Nadie lee ni escribe la tabla directamente: la app se apunta y se quita con dos funciones, y la
-- lee solo el servidor. Al apuntarse, el teléfono pasa a ser de quien tiene la sesión: si otra
-- persona entra en el mismo teléfono, los avisos de la anterior dejan de llegarle.

create table if not exists public.portal_devices (
  token text primary key check (char_length(token) between 20 and 4096),
  user_id uuid not null references auth.users (id) on delete cascade,
  is_admin boolean not null default false,
  info text not null default '' check (char_length(info) <= 120),
  created_at timestamptz not null default now(),
  seen_at timestamptz not null default now()
);
create index if not exists portal_devices_user_idx on public.portal_devices (user_id, seen_at desc);

alter table public.portal_devices enable row level security;
revoke all on public.portal_devices from public, anon, authenticated;
grant select, delete on public.portal_devices to service_role;

create or replace function public.portal_device_on(device_token text, device_info text default '')
returns void
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_user uuid := (select auth.uid());
begin
  if v_user is null then
    raise exception 'Inicia sesión.' using errcode = '42501';
  end if;
  insert into public.portal_devices (token, user_id, is_admin, info)
  values (device_token, v_user, coalesce((select private.is_admin()), false), left(coalesce(device_info, ''), 120))
  on conflict (token) do update
    set user_id = excluded.user_id, is_admin = excluded.is_admin, info = excluded.info, seen_at = now();
  -- Como mucho, los diez últimos teléfonos de cada persona.
  delete from public.portal_devices
  where user_id = v_user
    and token in (select d.token from public.portal_devices d where d.user_id = v_user order by d.seen_at desc offset 10);
end $$;

create or replace function public.portal_device_off(device_token text)
returns void
language sql
security definer
set search_path = ''
as $$
  delete from public.portal_devices where token = device_token and user_id = (select auth.uid());
$$;

revoke all on function public.portal_device_on(text, text), public.portal_device_off(text) from public, anon;
grant execute on function public.portal_device_on(text, text), public.portal_device_off(text) to authenticated;
