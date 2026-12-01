-- Avisos programados: «cuando empiece su turno».
--
-- Un anuncio, un recurso o un trabajo del estudio pueden guardarse con la hora a la que
-- avisar al cliente (notify_at; la app pone las 9:00 de Venezuela siguientes). Al insertarse,
-- la función `portal` no avisa si esa hora todavía no llega. Un trabajo de pg_cron mira cada
-- 15 minutos si hay alguno que ya toca y, solo entonces, llama a la función, que los manda y
-- marca notified_at para no repetirlos.

alter table public.portal_posts
  add column notify_at timestamptz,
  add column notified_at timestamptz;
alter table public.portal_resources
  add column notify_at timestamptz,
  add column notified_at timestamptz;
alter table public.portal_work
  add column notify_at timestamptz,
  add column notified_at timestamptz;

-- Solo los pendientes de avisar (los demás no hace falta encontrarlos).
create index portal_posts_notify_at_idx on public.portal_posts (notify_at)
  where notify and notify_at is not null and notified_at is null;
create index portal_resources_notify_at_idx on public.portal_resources (notify_at)
  where notify and notify_at is not null and notified_at is null;
create index portal_work_notify_at_idx on public.portal_work (notify_at)
  where notify and notify_at is not null and notified_at is null;

create or replace function private.portal_scheduled() returns void
language plpgsql security definer set search_path = '' as $$
declare
  secret text;
  target text;
begin
  -- Casi siempre no hay nada: entonces ni se llama a la función.
  if not exists (select 1 from public.portal_posts where notify and notify_at <= now() and notified_at is null)
    and not exists (select 1 from public.portal_resources where notify and notify_at <= now() and notified_at is null)
    and not exists (select 1 from public.portal_work where notify and notify_at <= now() and notified_at is null) then
    return;
  end if;
  select decrypted_secret into secret from vault.decrypted_secrets where name = 'portal_hook_secret';
  select decrypted_secret into target from vault.decrypted_secrets where name = 'portal_hook_url';
  if secret is null or target is null then
    return;
  end if;
  perform net.http_post(
    url := target,
    body := jsonb_build_object('action', 'scheduled'),
    headers := jsonb_build_object('content-type', 'application/json', 'x-portal-hook', secret),
    timeout_milliseconds := 20000
  );
end $$;
revoke all on function private.portal_scheduled() from public;

select cron.schedule('portal-avisos-programados', '*/15 * * * *', 'select private.portal_scheduled()');
