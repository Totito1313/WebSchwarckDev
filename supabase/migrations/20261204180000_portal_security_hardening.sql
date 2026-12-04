-- Portal v6: endurecimiento de seguridad (Bloque B1).
--
-- Cierra las brechas de base de datos, RLS, Storage y Realtime:
--   · C-2  Restringe portal_push.endpoint a proveedores oficiales de Push y limita suscripciones por usuario.
--   · C-3  Valida URLs en portal_content.refs (solo http/https) y límites de tamaño JSONB.
--   · H-1  Excluye en RLS SELECT borradores de Claude (idea), trabajo planned y avisos programados futuros (notify_at).
--   · H-2  Alinea RLS SELECT/INSERT de posts, submissions, comments y storage.objects con private.perm().
--   · H-4  Habilita políticas RLS en realtime.messages para canales Broadcast privados (portal-chat-<client_id>).
--   · H-5  Limpia y bloquea `uri` locales (file://) en portal_comments.attachments y valida prefijo de ruta + pertenencia de target_id.
--   · H-8  Valida esquemas en portal_clients.website y logo_url (bloquea javascript:/data:/file:).
--   · H-9  Limpia notify_at, notified_at y source en inserciones de cliente y filtra origin <> 'client' en portal_scheduled().
--   · M-1  Bloquea conectores MCP de portales archivados en portal_mcp_client().
--   · M-2  Restringe allowed_mime_types del bucket privado `portal` (sin .html, .svg ni .apk).
--   · M-5  Fija author desde portal_members en comentarios y entregas de cliente + límites de tamaño en columnas JSONB.

-- ── 1. Helpers de validación en esquema privado ──

create or replace function private.safe_http_url(u text) returns boolean
language sql immutable set search_path = '' as $$
  select u is not null
    and char_length(u) <= 2000
    and u ~* '^https?://[^\s<>"]+$';
$$;

create or replace function private.push_endpoint_ok(ep text) returns boolean
language sql immutable set search_path = '' as $$
  select ep is not null
    and char_length(ep) <= 2000
    and (
      ep ~ '^https://fcm\.googleapis\.com/'
      or ep ~ '^https://android\.googleapis\.com/gcm/send/'
      or ep ~ '^https://updates\.push\.services\.mozilla\.com/'
      or ep ~ '^https://([a-z0-9-]+\.)?push\.services\.mozilla\.com/'
      or ep ~ '^https://([a-z0-9-]+\.)?push\.apple\.com/'
      or ep ~ '^https://([a-z0-9-]+\.)?notify\.windows\.com/'
    );
$$;

create or replace function private.content_refs_ok(j jsonb) returns boolean
language sql immutable set search_path = '' as $$
  select jsonb_typeof(j) = 'array'
    and jsonb_array_length(j) <= 20
    and pg_column_size(j) < 20000
    and coalesce((
      select bool_and(
        jsonb_typeof(e) = 'object'
        and (
          not (e ? 'url')
          or coalesce(e ->> 'url', '') = ''
          or private.safe_http_url(e ->> 'url')
        )
      )
      from jsonb_array_elements(j) as e
    ), true);
$$;

create or replace function private.can_see_comment_target(c uuid, t text) returns boolean
language sql stable security definer set search_path = '' as $$
  select case t
    when 'portal' then private.is_member(c)
    when 'meeting' then private.is_member(c)
    when 'content' then private.perm(c, 'content.view')
    when 'task' then private.perm(c, 'tasks.view')
    when 'post' then private.perm(c, 'timeline.view')
    when 'work' then private.perm(c, 'report.view')
    else false
  end;
$$;

create or replace function private.can_read_storage(object_name text) returns boolean
language plpgsql stable security definer set search_path = '' as $$
declare
  cid_text text := split_part(object_name, '/', 1);
  folder text := split_part(object_name, '/', 2);
  cid uuid;
begin
  if cid_text !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' then
    return false;
  end if;
  cid := cid_text::uuid;
  if not private.is_member(cid) then
    return false;
  end if;
  if folder = 'contenido' then
    return private.perm(cid, 'content.view');
  elsif folder = 'recursos' then
    return private.perm(cid, 'resources.view');
  elsif folder = 'entregas' then
    return private.perm(cid, 'tasks.view') or private.perm(cid, 'send');
  elsif folder = 'anuncios' then
    return private.perm(cid, 'timeline.view');
  elsif folder in ('perfil', 'chat', 'brand', 'marca', 'portada', 'logo') then
    return true;
  end if;
  return private.perm(cid, 'resources.view');
end $$;

revoke all on function private.safe_http_url(text), private.push_endpoint_ok(text),
  private.content_refs_ok(jsonb), private.can_see_comment_target(uuid, text),
  private.can_read_storage(text) from public;
grant execute on function private.safe_http_url(text), private.push_endpoint_ok(text),
  private.content_refs_ok(jsonb), private.can_see_comment_target(uuid, text),
  private.can_read_storage(text) to authenticated, service_role;

-- ── 2. C-2: Restricción SSRF y tope de suscripciones en portal_push ──

delete from public.portal_push where not private.push_endpoint_ok(endpoint);

alter table public.portal_push drop constraint if exists portal_push_endpoint_check;
alter table public.portal_push
  add constraint portal_push_endpoint_check check (private.push_endpoint_ok(endpoint));

create or replace function private.portal_push_limit() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if new.user_id is not null then
    delete from public.portal_push
    where id in (
      select id from public.portal_push
      where user_id = new.user_id
      order by created_at desc
      offset 9
    );
  end if;
  return new;
end $$;
revoke all on function private.portal_push_limit() from public;

drop trigger if exists portal_push_limit on public.portal_push;
create trigger portal_push_limit
  before insert on public.portal_push
  for each row execute function private.portal_push_limit();

-- ── 3. C-3 / H-8 / M-5: Validación de URLs y límites JSONB ──

alter table public.portal_content drop constraint if exists portal_content_refs_check;
alter table public.portal_content
  add constraint portal_content_refs_check check (private.content_refs_ok(refs)) not valid;

alter table public.portal_content drop constraint if exists portal_content_assets_check;
alter table public.portal_content
  add constraint portal_content_assets_check
  check (jsonb_typeof(assets) = 'array' and pg_column_size(assets) < 30000) not valid;

alter table public.portal_posts drop constraint if exists portal_posts_attachments_check;
alter table public.portal_posts
  add constraint portal_posts_attachments_check
  check (jsonb_typeof(attachments) = 'array' and pg_column_size(attachments) < 30000) not valid;

alter table public.portal_members drop constraint if exists portal_members_prefs_check;
alter table public.portal_members
  add constraint portal_members_prefs_check
  check (jsonb_typeof(prefs) = 'object' and pg_column_size(prefs) < 10000) not valid;

alter table public.portal_clients drop constraint if exists portal_clients_website_scheme_check;
alter table public.portal_clients
  add constraint portal_clients_website_scheme_check
  check (website is null or website = '' or website ~* '^https?://' or website !~ ':') not valid;

alter table public.portal_clients drop constraint if exists portal_clients_logo_scheme_check;
alter table public.portal_clients
  add constraint portal_clients_logo_scheme_check
  check (logo_url is null or logo_url = '' or logo_url ~* '^https?://' or (logo_url !~ ':' and logo_url !~ '\.\.')) not valid;

-- ── 4. H-1 y H-2: Endurecimiento de políticas RLS (borradores, planned, notify_at y permisos) ──

alter policy "Miembros leen el calendario" on public.portal_content
  using (
    (select private.perm(client_id, 'content.view'))
    and not (origin = 'claude' and status = 'idea')
  );

alter policy "Miembros leen el trabajo" on public.portal_work
  using (
    (select private.perm(client_id, 'report.view'))
    and status <> 'planned'
    and (notify_at is null or notify_at <= now())
  );

alter policy "Miembros leen el tablón" on public.portal_posts
  using (
    (select private.perm(client_id, 'timeline.view'))
    and (origin = 'client' or notify_at is null or notify_at <= now())
  );

alter policy "Miembros leen los recursos" on public.portal_resources
  using (
    (select private.perm(client_id, 'resources.view'))
    and (origin = 'client' or notify_at is null or notify_at <= now())
  );

alter policy "Miembros leen lo enviado" on public.portal_submissions
  using (
    (select private.perm(client_id, 'tasks.view'))
    or (select private.perm(client_id, 'send'))
  );

alter policy "Miembros leen los comentarios" on public.portal_comments
  using ((select private.can_see_comment_target(client_id, target)));

-- ── 5. H-2 y M-2: Storage por permiso de carpeta y lista blanca de MIME ──

alter policy "Miembros leen los archivos de su portal" on storage.objects
  using (bucket_id = 'portal' and (select private.can_read_storage(name)));

alter policy "Miembros suben sus entregas" on storage.objects
  with check (
    bucket_id = 'portal'
    and (select private.member_of_path(name))
    and (storage.foldername(name))[3] = (select auth.uid())::text
    and (
      (storage.foldername(name))[2] = 'perfil'
      or (
        (storage.foldername(name))[2] = 'entregas'
        and (
          (select private.perm(split_part(name, '/', 1)::uuid, 'send'))
          or (select private.perm(split_part(name, '/', 1)::uuid, 'tasks.submit'))
        )
      )
      or (
        (storage.foldername(name))[2] = 'chat'
        and (select private.perm(split_part(name, '/', 1)::uuid, 'comment'))
      )
      or (
        (storage.foldername(name))[2] = 'recursos'
        and (select private.perm(split_part(name, '/', 1)::uuid, 'resources.upload'))
      )
    )
  );

update storage.buckets
set allowed_mime_types = array[
  'image/jpeg', 'image/png', 'image/webp', 'image/gif', 'image/heic', 'image/heif', 'image/avif',
  'application/pdf',
  'video/mp4', 'video/quicktime', 'video/webm',
  'audio/mpeg', 'audio/mp4', 'audio/ogg', 'audio/webm', 'audio/wav', 'audio/aac',
  'application/msword',
  'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
  'application/vnd.ms-excel',
  'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
  'application/vnd.ms-powerpoint',
  'application/vnd.openxmlformats-officedocument.presentationml.presentation',
  'text/plain', 'text/csv', 'application/zip'
]
where id = 'portal';

-- ── 6. H-5 y M-5: Guardas de portal_comments (sin file://, rutas válidas, target del cliente, author real) ──

-- Limpia rutas locales `uri` (file://...) guardadas anteriormente en mensajes del chat.
update public.portal_comments
set attachments = (
  select coalesce(jsonb_agg(elem - 'uri'), '[]'::jsonb)
  from jsonb_array_elements(attachments) as elem
)
where jsonb_typeof(attachments) = 'array'
  and attachments::text like '%"uri"%';

create or replace function private.portal_comments_guard() returns trigger
language plpgsql security invoker set search_path = '' as $$
declare
  elem jsonb;
  cleaned jsonb := '[]'::jsonb;
  p text;
  is_client boolean := (current_user = 'authenticated' and not private.is_admin());
  expected_prefix text;
  target_ok boolean := false;
begin
  if jsonb_typeof(new.attachments) <> 'array'
    or jsonb_array_length(new.attachments) > 4
    or pg_column_size(new.attachments) >= 10000 then
    raise exception 'Adjuntos no válidos.' using errcode = '22023';
  end if;

  if jsonb_typeof(new.refs) <> 'array'
    or jsonb_array_length(new.refs) > 4
    or pg_column_size(new.refs) >= 10000 then
    raise exception 'Referencias no válidas.' using errcode = '22023';
  end if;

  expected_prefix := case
    when is_client then new.client_id::text || '/chat/' || auth.uid()::text || '/'
    else new.client_id::text || '/chat/'
  end;

  for elem in select value from jsonb_array_elements(new.attachments) loop
    if jsonb_typeof(elem) <> 'object' then
      raise exception 'Adjunto no válido.' using errcode = '22023';
    end if;
    p := coalesce(elem ->> 'path', '');
    if p = '' or p like '%..%' or left(p, char_length(expected_prefix)) <> expected_prefix then
      raise exception 'Ruta de adjunto no permitida.' using errcode = '42501';
    end if;
    -- Nunca persistir `uri` (evita file:// roto y tracking externo zero-click).
    cleaned := cleaned || jsonb_build_array(elem - 'uri');
  end loop;
  new.attachments := cleaned;

  -- Verifica que target_id pertenezca a este client_id.
  if new.target = 'portal' then
    target_ok := (new.target_id = new.client_id);
  elsif new.target = 'content' then
    select exists(select 1 from public.portal_content where id = new.target_id and client_id = new.client_id) into target_ok;
  elsif new.target = 'task' then
    select exists(select 1 from public.portal_tasks where id = new.target_id and client_id = new.client_id) into target_ok;
  elsif new.target = 'post' then
    select exists(select 1 from public.portal_posts where id = new.target_id and client_id = new.client_id) into target_ok;
  elsif new.target = 'work' then
    select exists(select 1 from public.portal_work where id = new.target_id and client_id = new.client_id) into target_ok;
  elsif new.target = 'meeting' then
    select exists(select 1 from public.portal_meetings where id = new.target_id and client_id = new.client_id) into target_ok;
  end if;
  if not target_ok then
    raise exception 'El hilo no pertenece a este portal.' using errcode = '42501';
  end if;

  if is_client then
    new.user_id := auth.uid();
    new.from_studio := false;
    new.author := (
      select coalesce(nullif(m.name, ''), m.email)
      from public.portal_members m
      where m.client_id = new.client_id and m.user_id = auth.uid()
    );
  end if;
  return new;
end $$;
revoke all on function private.portal_comments_guard() from public;

drop trigger if exists portal_comments_guard on public.portal_comments;
create trigger portal_comments_guard
  before insert on public.portal_comments
  for each row execute function private.portal_comments_guard();

create or replace function private.portal_submissions_guard() returns trigger
language plpgsql security invoker set search_path = '' as $$
begin
  if current_user = 'authenticated' and not private.is_admin() then
    new.user_id := auth.uid();
    new.seen_at := null;
    new.author := (
      select coalesce(nullif(m.name, ''), m.email)
      from public.portal_members m
      where m.client_id = new.client_id and m.user_id = auth.uid()
    );
  end if;
  return new;
end $$;
revoke all on function private.portal_submissions_guard() from public;

drop trigger if exists portal_submissions_guard on public.portal_submissions;
create trigger portal_submissions_guard
  before insert on public.portal_submissions
  for each row execute function private.portal_submissions_guard();

-- ── 7. H-9: Limpiar notify_at, notified_at y source en altas de cliente + filtrar scheduled ──

create or replace function private.portal_client_insert() returns trigger
language plpgsql security invoker set search_path = '' as $$
begin
  if current_user = 'authenticated' and not private.is_admin() then
    new.created_by := auth.uid();
    new.origin := 'client';
    if tg_table_name = 'portal_content' then
      new.status := 'idea';
      new.client_verdict := null;
      new.client_note := null;
      new.client_verdict_at := null;
    elsif tg_table_name = 'portal_posts' then
      new.kind := 'announcement';
      new.pinned := false;
      new.occurred_at := now();
      new.notify_at := null;
      new.notified_at := null;
      new.source := null;
      new.author := (
        select coalesce(nullif(m.name, ''), m.email)
        from public.portal_members m
        where m.client_id = new.client_id and m.user_id = auth.uid()
      );
    elsif tg_table_name = 'portal_resources' then
      new.notify_at := null;
      new.notified_at := null;
    end if;
  end if;
  return new;
end $$;

create or replace function private.portal_scheduled() returns void
language plpgsql security definer set search_path = '' as $$
declare
  secret text;
  target text;
begin
  if not exists (select 1 from public.portal_posts where origin <> 'client' and notify and notify_at <= now() and notified_at is null)
    and not exists (select 1 from public.portal_resources where origin <> 'client' and notify and notify_at <= now() and notified_at is null)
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

-- ── 8. M-1: Bloquear conectores MCP de portales archivados ──

create or replace function public.portal_mcp_client(token text) returns uuid
language sql security definer set search_path = '' as $$
  update private.portal_mcp_keys k
  set last_used_at = now()
  from public.portal_clients p
  where k.client_id = p.id
    and not p.archived
    and k.token_hash = encode(extensions.digest(token, 'sha256'), 'hex')
  returning k.client_id;
$$;
revoke all on function public.portal_mcp_client(text) from public, anon, authenticated;
grant execute on function public.portal_mcp_client(text) to service_role;

-- ── 9. H-4: Canales Realtime privados para Broadcast del chat ──

create or replace function private.can_use_chat_topic(topic text) returns boolean
language plpgsql stable security definer set search_path = '' as $$
declare
  cid_text text;
begin
  if topic is null or left(topic, 12) <> 'portal-chat-' then
    return false;
  end if;
  cid_text := substring(topic from 13);
  if cid_text !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' then
    return false;
  end if;
  return private.is_admin() or private.is_member(cid_text::uuid);
end $$;
revoke all on function private.can_use_chat_topic(text) from public;
grant execute on function private.can_use_chat_topic(text) to authenticated, service_role;

do $$
begin
  if exists (
    select 1 from information_schema.tables
    where table_schema = 'realtime' and table_name = 'messages'
  ) then
    execute 'drop policy if exists "Portal chat broadcast read" on realtime.messages';
    execute 'drop policy if exists "Portal chat broadcast write" on realtime.messages';
    execute $pol$
      create policy "Portal chat broadcast read" on realtime.messages
        for select to authenticated
        using (
          extension in ('broadcast', 'presence')
          and (select private.can_use_chat_topic(realtime.topic()))
        )
    $pol$;
    execute $pol$
      create policy "Portal chat broadcast write" on realtime.messages
        for insert to authenticated
        with check (
          extension in ('broadcast', 'presence')
          and (select private.can_use_chat_topic(realtime.topic()))
        )
    $pol$;
  end if;
end $$;
