-- Espacios: un frente de trabajo por encima de los proyectos (como los equipos de Linear).
--
-- Decisión del 11 de diciembre de 2026 (opción A, «Espacios por frente»):
--   · Cinco espacios: GTC, PBR, FFH, TSM (grupo «Patricio Fernández») y SCH (el Estudio, uno solo
--     para todo lo interno, con un proyecto por producto).
--   · Patricio Fernández es un solo cliente con tres datos de facturación; cada espacio de su grupo
--     factura con el suyo (`billingProfileId` en el espacio).
--   · En GTC solo van tareas y horas: `invoicing = false` y la app no ofrece facturar.
--
-- El cliente sigue siendo «a quién se factura»; el espacio es «dónde se trabaja».
--
-- Cómo se guarda el espacio de cada fila: los clientes escriben `spaceId` dentro de `data`, como
-- ya hacen con `brandId` o `projectId`. Aquí `space_id` es una columna generada a partir de `data`,
-- así que `crm_sync_push` no cambia para esas tablas y las reglas de acceso pueden usarla.
--
-- Acceso: el administrador sigue viéndolo todo. `crm_space_members` da a otra cuenta acceso a un
-- solo espacio (lectura, o lectura y escritura con el rol `editor`) por la API REST. La
-- sincronización completa (`crm_sync_pull` / `crm_sync_push`) sigue siendo solo del estudio.

-- ── 1. Tabla de espacios ──

create table if not exists public.crm_spaces (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  key text not null default '' check (key = '' or key ~ '^[A-Z][A-Z0-9]{1,3}$'),
  name text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 40000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

-- Subdivisiones: un espacio puede ir dentro de otro (`parentId` en `data`).
alter table public.crm_spaces
  add column if not exists parent_id text generated always as (coalesce(data ->> 'parentId', '')) stored;
create index if not exists crm_spaces_parent_idx on public.crm_spaces (parent_id) where parent_id <> '';

create unique index if not exists crm_spaces_key_uniq
  on public.crm_spaces (key) where deleted_at is null and key <> '';
create index if not exists crm_spaces_sync_idx on public.crm_spaces (server_updated_at, id);

drop trigger if exists crm_spaces_touch on public.crm_spaces;
create trigger crm_spaces_touch before insert or update on public.crm_spaces
  for each row execute function private.crm_touch();

alter table public.crm_spaces enable row level security;
revoke all on public.crm_spaces from anon, authenticated;
grant select, insert, update, delete on public.crm_spaces to authenticated;
grant all on public.crm_spaces to service_role;

drop policy if exists "Estudio: todo" on public.crm_spaces;
create policy "Estudio: todo" on public.crm_spaces for all to authenticated
  using ((select private.is_admin())) with check ((select private.is_admin()));

-- ── 2. Miembros de un espacio ──

create table if not exists public.crm_space_members (
  space_id text not null references public.crm_spaces (id) on delete cascade,
  user_id uuid not null references auth.users (id) on delete cascade,
  role text not null default 'viewer' check (role in ('viewer', 'editor')),
  created_at timestamptz not null default now(),
  primary key (space_id, user_id)
);

create index if not exists crm_space_members_user_idx on public.crm_space_members (user_id);

alter table public.crm_space_members enable row level security;
revoke all on public.crm_space_members from anon, authenticated;
grant select, insert, update, delete on public.crm_space_members to authenticated;
grant all on public.crm_space_members to service_role;

drop policy if exists "Estudio: todo" on public.crm_space_members;
create policy "Estudio: todo" on public.crm_space_members for all to authenticated
  using ((select private.is_admin())) with check ((select private.is_admin()));

drop policy if exists "Miembro: ve lo suyo" on public.crm_space_members;
create policy "Miembro: ve lo suyo" on public.crm_space_members for select to authenticated
  using (user_id = (select auth.uid()));

-- ── 3. Quién puede ver o escribir en un espacio ──

-- El espacio y los de encima (padre, abuelo…): ser miembro de un espacio da acceso a sus
-- subdivisiones. Se corta a 10 niveles para que un ciclo no deje la consulta dando vueltas.
create or replace function private.space_and_ancestors(p_space text) returns setof text
language sql stable security definer set search_path = ''
as $$
  with recursive up(id, depth) as (
    select p_space, 0
    union
    select s.parent_id, up.depth + 1
      from public.crm_spaces s
      join up on s.id = up.id
     where s.parent_id <> '' and s.deleted_at is null and up.depth < 10
  )
  select id from up where coalesce(id, '') <> '';
$$;

create or replace function private.can_see_space(p_space text) returns boolean
language sql stable security definer set search_path = ''
as $$
  select (select private.is_admin())
    or (
      coalesce(p_space, '') <> ''
      and exists (
        select 1 from public.crm_space_members m
        where m.user_id = (select auth.uid())
          and m.space_id in (select private.space_and_ancestors(p_space))
      )
    );
$$;

create or replace function private.can_edit_space(p_space text) returns boolean
language sql stable security definer set search_path = ''
as $$
  select (select private.is_admin())
    or (
      coalesce(p_space, '') <> ''
      and exists (
        select 1 from public.crm_space_members m
        where m.user_id = (select auth.uid()) and m.role = 'editor'
          and m.space_id in (select private.space_and_ancestors(p_space))
      )
    );
$$;

revoke all on function private.space_and_ancestors(text) from public;
grant execute on function private.space_and_ancestors(text) to authenticated;
revoke all on function private.can_see_space(text) from public;
revoke all on function private.can_edit_space(text) from public;
grant execute on function private.can_see_space(text) to authenticated;
grant execute on function private.can_edit_space(text) to authenticated;

drop policy if exists "Miembro: ve su espacio" on public.crm_spaces;
create policy "Miembro: ve su espacio" on public.crm_spaces for select to authenticated
  using (deleted_at is null and (select private.can_see_space(id)));

-- ── 4. `space_id` en las tablas que viven dentro de un espacio ──
-- Columna generada desde `data->>'spaceId'`: los clientes no tienen que enviarla aparte.
-- Las filas sin espacio (`''`) siguen siendo solo del estudio.

do $$
declare
  t text;
  spaced text[] := array[
    'crm_projects', 'crm_tasks', 'crm_time_entries', 'crm_docs', 'crm_expenses',
    'crm_leads', 'crm_pages', 'crm_campaigns', 'crm_posts'
  ];
begin
  foreach t in array spaced loop
    if not exists (
      select 1 from information_schema.columns
      where table_schema = 'public' and table_name = t and column_name = 'space_id'
    ) then
      execute format(
        'alter table public.%I add column space_id text generated always as (coalesce(data ->> %L, %L)) stored',
        t, 'spaceId', ''
      );
    end if;
    execute format('create index if not exists %I on public.%I (space_id) where deleted_at is null', t || '_space_idx', t);

    execute format('drop policy if exists "Espacio: miembros leen" on public.%I', t);
    execute format(
      'create policy "Espacio: miembros leen" on public.%I for select to authenticated
         using (deleted_at is null and space_id <> %L and (select private.can_see_space(space_id)))',
      t, ''
    );
    execute format('drop policy if exists "Espacio: editores crean" on public.%I', t);
    execute format(
      'create policy "Espacio: editores crean" on public.%I for insert to authenticated
         with check (space_id <> %L and (select private.can_edit_space(space_id)))',
      t, ''
    );
    execute format('drop policy if exists "Espacio: editores cambian" on public.%I', t);
    execute format(
      'create policy "Espacio: editores cambian" on public.%I for update to authenticated
         using (space_id <> %L and (select private.can_edit_space(space_id)))
         with check (space_id <> %L and (select private.can_edit_space(space_id)))',
      t, '', ''
    );
  end loop;
end $$;

-- ── 5. Un portal de cliente se ata a un espacio ──
-- Vacío = como hasta ahora (sin espacio). La pantalla del portal filtra por él.

do $$
begin
  if to_regclass('public.portal_clients') is not null then
    alter table public.portal_clients add column if not exists space_id text not null default '';
    create index if not exists portal_clients_space_idx on public.portal_clients (space_id);
  end if;
end $$;

-- ── 6. Los cinco espacios de partida ──
-- Ids fijos: el escritorio y el móvil crean los mismos si aún no han bajado nada, sin duplicarlos.

insert into public.crm_spaces (id, key, name, data) values
  ('space_gtc', 'GTC', 'Global Talent Connections',
   '{"key":"GTC","name":"Global Talent Connections","color":"blue","group":"","order":1,"invoicing":false,"currency":"USD"}'),
  ('space_pbr', 'PBR', 'Patryk BioHacker',
   '{"key":"PBR","name":"Patryk BioHacker","color":"green","group":"Patricio Fernández","order":2,"invoicing":true,"currency":"USD"}'),
  ('space_ffh', 'FFH', 'FisioForHealth',
   '{"key":"FFH","name":"FisioForHealth","color":"teal","group":"Patricio Fernández","order":3,"invoicing":true,"currency":"USD"}'),
  ('space_tsm', 'TSM', 'Total Safety Management',
   '{"key":"TSM","name":"Total Safety Management","color":"amber","group":"Patricio Fernández","order":4,"invoicing":true,"currency":"USD"}'),
  ('space_sch', 'SCH', 'Estudio',
   '{"key":"SCH","name":"Estudio","color":"purple","group":"","order":5,"invoicing":true,"internal":true,"currency":"USD"}')
on conflict (id) do nothing;

-- ── 7. Sincronización: `crm_spaces` entra en pull y push ──

create or replace function public.crm_sync_pull(
  p_cursors jsonb default '{}'::jsonb,
  p_limit integer default 500
)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_limit integer := greatest(1, least(coalesce(p_limit, 500), 1000));
  v_now timestamptz := clock_timestamp();
  v_tables jsonb := '{}'::jsonb;
  v_has_more jsonb := '{}'::jsonb;
  v_allowed text[] := array[
    'crm_settings', 'crm_spaces', 'crm_customers', 'crm_catalog', 'crm_paytemplates',
    'crm_docs', 'crm_doc_payments', 'crm_doc_shares', 'crm_doc_events',
    'crm_projects', 'crm_tasks', 'crm_time_entries', 'crm_expenses',
    'crm_vendors', 'crm_categories', 'crm_pages', 'crm_leads',
    'crm_brands', 'crm_campaigns', 'crm_posts'
  ];
  t text;
  v_since timestamptz;
  v_rows jsonb;
  v_count integer;
begin
  if not (select private.is_admin()) then
    raise exception 'Acceso restringido al estudio.' using errcode = '42501';
  end if;

  foreach t in array v_allowed loop
    if p_cursors ? t and nullif(p_cursors ->> t, '') is not null then
      v_since := (p_cursors ->> t)::timestamptz;
    else
      v_since := '1970-01-01T00:00:00Z'::timestamptz;
    end if;

    execute format(
      'select coalesce(jsonb_agg(row_to_json(sub)), ''[]''::jsonb), count(*)
       from (
         select * from public.%I
         where server_updated_at > $1
         order by server_updated_at asc, id asc
         limit $2
       ) sub',
      t
    ) into v_rows, v_count using v_since, v_limit + 1;

    if v_count > v_limit then
      v_has_more := jsonb_set(v_has_more, array[t], 'true'::jsonb, true);
      v_rows := (
        select coalesce(jsonb_agg(elem), '[]'::jsonb)
        from (
          select value as elem
          from jsonb_array_elements(v_rows) with ordinality
          where ordinality <= v_limit
        ) cut
      );
    else
      v_has_more := jsonb_set(v_has_more, array[t], 'false'::jsonb, true);
    end if;

    v_tables := jsonb_set(v_tables, array[t], v_rows, true);
  end loop;

  return jsonb_build_object(
    'server_time', v_now,
    'tables', v_tables,
    'has_more', v_has_more
  );
end $$;

revoke all on function public.crm_sync_pull(jsonb, integer) from public, anon;
grant execute on function public.crm_sync_pull(jsonb, integer) to authenticated, service_role;

-- El push de siempre pasa a `private.crm_sync_push_tables` sin cambios; el nuevo
-- `public.crm_sync_push` guarda los espacios y le pasa el resto en el mismo orden.
do $$
begin
  if to_regprocedure('private.crm_sync_push_tables(jsonb)') is null
     and to_regprocedure('public.crm_sync_push(jsonb)') is not null then
    alter function public.crm_sync_push(jsonb) set schema private;
    alter function private.crm_sync_push(jsonb) rename to crm_sync_push_tables;
  end if;
end $$;

revoke all on function private.crm_sync_push_tables(jsonb) from public, anon, authenticated;

create or replace function public.crm_sync_push(p_ops jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_op jsonb;
  v_id text;
  v_action text;
  v_data jsonb;
  v_key text;
  v_rest jsonb := '[]'::jsonb;
  v_results jsonb := '[]'::jsonb;
  v_inner jsonb;
begin
  if not (select private.is_admin()) then
    raise exception 'Acceso restringido al estudio.' using errcode = '42501';
  end if;
  if jsonb_typeof(p_ops) <> 'array' or jsonb_array_length(p_ops) > 100 then
    raise exception 'Lote de sincronización no válido (máximo 100 operaciones).' using errcode = '22023';
  end if;

  for v_op in select value from jsonb_array_elements(p_ops) loop
    if coalesce(v_op ->> 'table', '') <> 'crm_spaces' then
      v_rest := v_rest || jsonb_build_array(v_op);
      continue;
    end if;

    v_action := coalesce(v_op ->> 'op', 'upsert');
    v_id := coalesce(v_op ->> 'id', v_op -> 'row' ->> 'id', '');
    if v_id = '' then
      raise exception 'Falta id en operación sobre crm_spaces' using errcode = '22023';
    end if;

    if v_action = 'delete' then
      update public.crm_spaces set deleted_at = now() where id = v_id;
      v_results := v_results || jsonb_build_array(jsonb_build_object('table', 'crm_spaces', 'id', v_id, 'op', 'delete', 'ok', true));
      continue;
    end if;

    v_data := case
      when jsonb_typeof(v_op -> 'row' -> 'data') = 'object' then v_op -> 'row' -> 'data'
      else coalesce(v_op -> 'row', '{}'::jsonb)
    end;
    v_key := upper(coalesce(v_data ->> 'key', ''));
    if v_key <> '' and v_key !~ '^[A-Z][A-Z0-9]{1,3}$' then
      raise exception 'Clave de espacio no válida: %', v_key using errcode = '22023';
    end if;

    insert into public.crm_spaces (id, key, name, data, deleted_at)
    values (v_id, v_key, coalesce(v_data ->> 'name', ''), v_data, null)
    on conflict (id) do update set key = excluded.key, name = excluded.name, data = excluded.data, deleted_at = null;

    v_results := v_results || jsonb_build_array(jsonb_build_object('table', 'crm_spaces', 'id', v_id, 'op', 'upsert', 'ok', true));
  end loop;

  if jsonb_array_length(v_rest) > 0 then
    v_inner := private.crm_sync_push_tables(v_rest);
    v_results := v_results || coalesce(v_inner -> 'results', '[]'::jsonb);
  end if;

  return jsonb_build_object('server_time', clock_timestamp(), 'results', v_results);
end $$;

revoke all on function public.crm_sync_push(jsonb) from public, anon;
grant execute on function public.crm_sync_push(jsonb) to authenticated, service_role;

-- ── 8. Avisos en tiempo real ──

do $$
begin
  if exists (select 1 from pg_publication where pubname = 'supabase_realtime')
     and not exists (
       select 1 from pg_publication_tables
       where pubname = 'supabase_realtime' and schemaname = 'public' and tablename = 'crm_spaces'
     ) then
    alter publication supabase_realtime add table public.crm_spaces;
  end if;
end $$;
