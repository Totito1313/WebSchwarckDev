-- Unifica los calendarios de Marketing (`crm_posts` + `crm_brands`) y Portal de clientes
-- (`portal_content` + `portal_clients`) para cualquier marca vinculada a un portal
-- (`portal_clients.crm_brand_id`).
--
-- Mantiene intactas ambas tablas y sus RLS/buckets para no romper la app móvil/web del cliente:
-- - `portal_content.crm_post_id` enlaza cada pieza del portal con su fila en `crm_posts`.
-- - Triggers bidireccionales `SECURITY DEFINER` en `private` (con `SET search_path = ''` y guardia
--   `pg_trigger_depth() > 1`) sincronizan altas, ediciones, bajas suaves y veredictos del cliente
--   (`client_verdict`, `client_note`) sin duplicar filas ni pisar archivos del bucket `portal`.

alter table public.portal_content add column if not exists crm_post_id text;

create unique index if not exists portal_content_client_crm_post_uidx
  on public.portal_content (client_id, crm_post_id)
  where crm_post_id is not null and deleted_at is null;

create index if not exists portal_content_crm_post_idx
  on public.portal_content (crm_post_id)
  where crm_post_id is not null;

-- ── Traducciones de estados, formatos y roles entre Marketing y Portal ──

create or replace function private.crm_to_portal_status(s text)
returns text
language sql
immutable
set search_path = ''
as $$
  select case coalesce(s, 'idea')
    when 'idea' then 'idea'
    when 'guion' then 'production'
    when 'diseno' then 'production'
    when 'aprobado' then 'approved'
    when 'programado' then 'scheduled'
    when 'publicado' then 'published'
    else 'idea'
  end;
$$;

create or replace function private.portal_to_crm_status(s text)
returns text
language sql
immutable
set search_path = ''
as $$
  select case coalesce(s, 'idea')
    when 'idea' then 'idea'
    when 'production' then 'diseno'
    when 'review' then 'diseno'
    when 'approved' then 'aprobado'
    when 'scheduled' then 'programado'
    when 'published' then 'publicado'
    else 'idea'
  end;
$$;

create or replace function private.crm_to_portal_format(f text)
returns text
language sql
immutable
set search_path = ''
as $$
  select case coalesce(f, 'imagen')
    when 'imagen' then 'post'
    when 'post' then 'post'
    when 'carrusel' then 'carrusel'
    when 'reel' then 'reel'
    when 'historia' then 'historia'
    when 'video' then 'video'
    else 'post'
  end;
$$;

create or replace function private.portal_to_crm_format(f text)
returns text
language sql
immutable
set search_path = ''
as $$
  select case coalesce(f, 'post')
    when 'post' then 'imagen'
    when 'carrusel' then 'carrusel'
    when 'reel' then 'reel'
    when 'historia' then 'historia'
    when 'video' then 'video'
    else 'imagen'
  end;
$$;

create or replace function private.crm_to_portal_funnel(r text)
returns text
language sql
immutable
set search_path = ''
as $$
  select case coalesce(r, '')
    when 'tof' then 'atraccion'
    when 'mof' then 'autoridad'
    when 'bof' then 'conversion'
    when 'com' then 'comunidad'
    else null
  end;
$$;

create or replace function private.portal_to_crm_funnel(f text)
returns text
language sql
immutable
set search_path = ''
as $$
  select case coalesce(f, '')
    when 'atraccion' then 'tof'
    when 'autoridad' then 'mof'
    when 'conversion' then 'bof'
    when 'comunidad' then 'com'
    else 'tof'
  end;
$$;

-- ── Enlace inicial de filas existentes (sin disparar notificaciones push del portal) ──

alter table public.portal_content disable trigger portal_content_hook;

with linked_pairs as (
  select distinct on (pc.id)
    pc.id as portal_id,
    cp.id as crm_id
  from public.portal_content pc
  join public.portal_clients cl
    on cl.id = pc.client_id
   and cl.crm_brand_id is not null
   and cl.crm_brand_id <> ''
   and cl.deleted_at is null
  join public.crm_posts cp
    on cp.brand_id = cl.crm_brand_id
   and cp.deleted_at is null
   and cp.date = pc.date::text
   and lower(trim(regexp_replace(cp.title, '^(reel|post|carrusel|historia|video)\s*·\s*', '', 'i')))
     = lower(trim(regexp_replace(pc.title, '^(reel|post|carrusel|historia|video)\s*·\s*', '', 'i')))
  where pc.deleted_at is null
    and pc.crm_post_id is null
  order by pc.id, cp.created_at asc
)
update public.portal_content pc
set crm_post_id = lp.crm_id
from linked_pairs lp
where pc.id = lp.portal_id
  and not exists (
    select 1 from public.portal_content dup
    where dup.client_id = pc.client_id
      and dup.crm_post_id = lp.crm_id
      and dup.deleted_at is null
      and dup.id <> pc.id
  );

-- Estampa `portalContentId` y el veredicto del cliente en `crm_posts.data`, y alinea estados
-- cuando una publicación ya está publicada en Marketing o aprobada en el Portal.
update public.crm_posts cp
set
  status = case
    when cp.status = 'publicado' or pc.status = 'published' then 'publicado'
    when pc.status = 'scheduled' and cp.status not in ('publicado') then 'programado'
    when pc.status = 'approved' and cp.status in ('idea', 'guion', 'diseno') then 'aprobado'
    else cp.status
  end,
  data = coalesce(cp.data, '{}'::jsonb)
    || jsonb_build_object('portalContentId', pc.id::text)
    || case when pc.client_verdict is not null then jsonb_build_object('clientVerdict', pc.client_verdict) else '{}'::jsonb end
    || case when nullif(trim(coalesce(pc.client_note, '')), '') is not null then jsonb_build_object('clientNote', pc.client_note) else '{}'::jsonb end
    || case when nullif(trim(coalesce(pc.client_verdict_name, '')), '') is not null then jsonb_build_object('clientVerdictName', pc.client_verdict_name) else '{}'::jsonb end
from public.portal_content pc
where pc.crm_post_id = cp.id
  and pc.deleted_at is null
  and cp.deleted_at is null;

update public.portal_content pc
set status = 'published'
from public.crm_posts cp
where pc.crm_post_id = cp.id
  and pc.deleted_at is null
  and cp.deleted_at is null
  and cp.status = 'publicado'
  and pc.status <> 'published';

alter table public.portal_content enable trigger portal_content_hook;

-- ── Trigger 1: Marketing (`crm_posts`) → Portal (`portal_content`) ──

create or replace function private.sync_crm_post_to_portal()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_client_id uuid;
  v_existing public.portal_content%rowtype;
  v_new_id uuid;
  v_title text;
  v_date date;
  v_time time;
  v_format text;
  v_funnel text;
  v_status text;
  v_link text;
  v_campaign text;
  v_origin text;
begin
  if pg_trigger_depth() > 1 then
    return new;
  end if;

  if coalesce(new.brand_id, '') = '' then
    return new;
  end if;

  select cl.id into v_client_id
  from public.portal_clients cl
  where cl.crm_brand_id = new.brand_id
    and cl.archived = false
    and cl.deleted_at is null
  order by cl.created_at asc
  limit 1;

  if v_client_id is null then
    return new;
  end if;

  if new.deleted_at is not null then
    update public.portal_content
    set deleted_at = new.deleted_at
    where client_id = v_client_id
      and crm_post_id = new.id
      and deleted_at is null;
    return new;
  end if;

  if coalesce(new.date, '') !~ '^\d{4}-\d{2}-\d{2}$' then
    return new;
  end if;

  begin
    v_date := new.date::date;
  exception when others then
    return new;
  end;

  v_title := left(coalesce(nullif(trim(coalesce(new.title, '')), ''), 'Sin título'), 200);
  v_time := case when coalesce(new.data->>'time', '') ~ '^([01]?\d|2[0-3]):[0-5]\d$' then (new.data->>'time')::time else null end;
  v_format := private.crm_to_portal_format(new.data->>'format');
  v_funnel := private.crm_to_portal_funnel(new.data->>'role');
  v_status := private.crm_to_portal_status(new.status);
  v_link := case when coalesce(new.data->>'url', '') ~ '^https?://' then left(new.data->>'url', 500) else null end;
  v_origin := case when coalesce(new.data->>'origin', '') = 'claude' then 'claude' else 'studio' end;

  if coalesce(new.campaign_id, '') <> '' then
    select left(c.name, 120) into v_campaign
    from public.crm_campaigns c
    where c.id = new.campaign_id and c.deleted_at is null
    limit 1;
  end if;

  select * into v_existing
  from public.portal_content pc
  where pc.client_id = v_client_id
    and pc.crm_post_id = new.id
    and pc.deleted_at is null
  limit 1;

  if found then
    -- No saca al cliente de «Para revisar» si en Marketing solo se editó texto estando en idea/guion/diseño.
    if v_existing.status = 'review' and new.status in ('idea', 'guion', 'diseno') then
      v_status := 'review';
    end if;

    update public.portal_content
    set
      title = v_title,
      date = v_date,
      time = coalesce(v_time, time),
      format = v_format,
      status = v_status,
      funnel = coalesce(v_funnel, funnel),
      pillar = coalesce(nullif(left(trim(coalesce(new.data->>'pillar', '')), 80), ''), pillar),
      caption = case when new.data ? 'copyIg' then nullif(left(coalesce(new.data->>'copyIg', ''), 5000), '') else caption end,
      hashtags = case when new.data ? 'hashtags' then nullif(left(coalesce(new.data->>'hashtags', ''), 1000), '') else hashtags end,
      script = case when new.data ? 'visualScript' then nullif(left(coalesce(new.data->>'visualScript', ''), 8000), '') else script end,
      notes = case when new.data ? 'notes' then nullif(left(coalesce(new.data->>'notes', ''), 5000), '') else notes end,
      link = coalesce(v_link, link),
      campaign = coalesce(v_campaign, campaign)
    where id = v_existing.id
      and (
        title is distinct from v_title
        or date is distinct from v_date
        or time is distinct from coalesce(v_time, time)
        or format is distinct from v_format
        or status is distinct from v_status
        or funnel is distinct from coalesce(v_funnel, funnel)
        or pillar is distinct from coalesce(nullif(left(trim(coalesce(new.data->>'pillar', '')), 80), ''), pillar)
        or caption is distinct from (case when new.data ? 'copyIg' then nullif(left(coalesce(new.data->>'copyIg', ''), 5000), '') else caption end)
        or hashtags is distinct from (case when new.data ? 'hashtags' then nullif(left(coalesce(new.data->>'hashtags', ''), 1000), '') else hashtags end)
        or script is distinct from (case when new.data ? 'visualScript' then nullif(left(coalesce(new.data->>'visualScript', ''), 8000), '') else script end)
        or notes is distinct from (case when new.data ? 'notes' then nullif(left(coalesce(new.data->>'notes', ''), 5000), '') else notes end)
        or link is distinct from coalesce(v_link, link)
        or campaign is distinct from coalesce(v_campaign, campaign)
      );
  else
    insert into public.portal_content (
      client_id, crm_post_id, title, date, time, channel, channels, format, status,
      funnel, pillar, caption, hashtags, script, notes, link, campaign, notify, origin
    ) values (
      v_client_id, new.id, v_title, v_date, v_time, 'instagram', array['instagram'], v_format, v_status,
      v_funnel,
      nullif(left(trim(coalesce(new.data->>'pillar', '')), 80), ''),
      nullif(left(coalesce(new.data->>'copyIg', ''), 5000), ''),
      nullif(left(coalesce(new.data->>'hashtags', ''), 1000), ''),
      nullif(left(coalesce(new.data->>'visualScript', ''), 8000), ''),
      nullif(left(coalesce(new.data->>'notes', ''), 5000), ''),
      v_link,
      v_campaign,
      false,
      v_origin
    )
    returning id into v_new_id;

    if v_new_id is not null then
      update public.crm_posts
      set data = coalesce(data, '{}'::jsonb) || jsonb_build_object('portalContentId', v_new_id::text)
      where id = new.id;
    end if;
  end if;

  return new;
end;
$$;

drop trigger if exists crm_posts_sync_portal on public.crm_posts;
create trigger crm_posts_sync_portal
  after insert or update on public.crm_posts
  for each row execute function private.sync_crm_post_to_portal();

-- ── Trigger 2: Portal (`portal_content`) → Marketing (`crm_posts`) ──

create or replace function private.sync_portal_to_crm()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_brand_id text;
  v_space_id text;
  v_post_id text;
  v_crm_status text;
  v_existing public.crm_posts%rowtype;
  v_data jsonb;
  v_title text;
  v_date text;
  v_time text;
  v_now text;
begin
  if pg_trigger_depth() > 1 then
    return new;
  end if;

  select cl.crm_brand_id, nullif(cl.space_id, '') into v_brand_id, v_space_id
  from public.portal_clients cl
  where cl.id = new.client_id
    and cl.deleted_at is null;

  if coalesce(v_brand_id, '') = '' then
    return new;
  end if;

  v_post_id := coalesce(nullif(new.crm_post_id, ''), 'mpst_p_' || left(replace(new.id::text, '-', ''), 24));

  if new.deleted_at is not null then
    update public.crm_posts
    set deleted_at = new.deleted_at
    where id = v_post_id and deleted_at is null;
    return new;
  end if;

  v_crm_status := private.portal_to_crm_status(new.status);
  if new.client_verdict = 'approved' and new.status in ('review', 'approved') then
    v_crm_status := 'aprobado';
  end if;

  v_title := left(coalesce(new.title, ''), 160);
  v_date := coalesce(to_char(new.date, 'YYYY-MM-DD'), '');
  v_now := to_char(now() at time zone 'UTC', 'YYYY-MM-DD HH24:MI:SS');

  select * into v_existing from public.crm_posts cp where cp.id = v_post_id limit 1;

  if found then
    v_data := coalesce(v_existing.data, '{}'::jsonb);
  else
    v_data := jsonb_build_object(
      'id', v_post_id,
      'brandId', v_brand_id,
      'campaignId', '',
      'category', 'Producto',
      'color', '#00b8d4',
      'assignee', '',
      'assetUrl', '',
      'copyFb', '',
      'metrics', '{}'::jsonb,
      'origin', coalesce(new.origin, 'studio')
    );
  end if;

  v_time := coalesce(to_char(new.time, 'HH24:MI'), v_data->>'time', '12:00');

  v_data := v_data || jsonb_build_object(
    'id', v_post_id,
    'brandId', v_brand_id,
    'title', v_title,
    'date', v_date,
    'time', v_time,
    'format', private.portal_to_crm_format(new.format),
    'role', private.portal_to_crm_funnel(new.funnel),
    'status', v_crm_status
  );

  v_data := v_data || jsonb_build_object(
    'pillar', coalesce(new.pillar, v_data->>'pillar', ''),
    'copyIg', left(coalesce(new.caption, v_data->>'copyIg', ''), 2200),
    'hashtags', left(coalesce(new.hashtags, v_data->>'hashtags', ''), 600),
    'visualScript', left(coalesce(new.script, v_data->>'visualScript', ''), 4000),
    'notes', left(coalesce(new.notes, v_data->>'notes', ''), 2000),
    'url', coalesce(new.link, v_data->>'url', ''),
    'portalContentId', new.id::text,
    'clientVerdict', coalesce(new.client_verdict, ''),
    'clientNote', coalesce(new.client_note, ''),
    'clientVerdictName', coalesce(new.client_verdict_name, ''),
    'updatedAt', v_now
  );

  if new.production is not null and new.production <> '{}'::jsonb then
    v_data := v_data || jsonb_build_object('production', new.production);
  end if;

  if found then
    update public.crm_posts
    set
      title = v_title,
      brand_id = v_brand_id,
      status = v_crm_status,
      date = v_date,
      space_id = coalesce(space_id, v_space_id),
      deleted_at = null,
      data = v_data
    where id = v_post_id;
  else
    insert into public.crm_posts (id, title, brand_id, campaign_id, status, date, space_id, data)
    values (v_post_id, v_title, v_brand_id, '', v_crm_status, v_date, v_space_id, v_data);
  end if;

  if new.crm_post_id is null then
    update public.portal_content set crm_post_id = v_post_id where id = new.id;
  end if;

  return new;
end;
$$;

drop trigger if exists portal_content_sync_crm on public.portal_content;
create trigger portal_content_sync_crm
  after insert or update on public.portal_content
  for each row execute function private.sync_portal_to_crm();

-- ── Trigger 3: Identidad básica de Marca (`crm_brands`) → Portal (`portal_clients`) ──

create or replace function private.sync_brand_to_portal_client()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_accent text;
  v_ig text;
  v_web text;
  v_ind text;
begin
  if pg_trigger_depth() > 1 or new.deleted_at is not null then
    return new;
  end if;

  v_accent := nullif(trim(coalesce(new.data->'colors'->>'secondary', '')), '');
  v_ig := nullif(trim(coalesce(new.data->>'handle', '')), '');
  v_web := nullif(trim(coalesce(new.data->>'link', '')), '');
  v_ind := nullif(trim(coalesce(new.data->>'industry', '')), '');

  update public.portal_clients
  set
    accent = case when v_accent ~ '^#[0-9a-fA-F]{6}$' and (accent = '#00b8d4' or accent is null) then lower(v_accent) else accent end,
    instagram = coalesce(nullif(instagram, ''), v_ig),
    website = coalesce(nullif(website, ''), v_web),
    industry = coalesce(nullif(industry, ''), v_ind)
  where crm_brand_id = new.id
    and deleted_at is null;

  return new;
end;
$$;

drop trigger if exists crm_brands_sync_portal on public.crm_brands;
create trigger crm_brands_sync_portal
  after update on public.crm_brands
  for each row execute function private.sync_brand_to_portal_client();
