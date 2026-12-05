-- Schwarck Platform v2 — Fase 1A (ADR-001 / F10):
-- Unificación de Negocio (antes en Cloudflare KV) dentro de Supabase Postgres + Storage,
-- columnas de sincronización Offline-First (server_updated_at + deleted_at) en crm_* y portal_*,
-- numeración correlativa atómica, RPCs de sync delta (crm_sync_pull / crm_sync_push),
-- trigger nativo hacia portal_documents y bucket privado `negocio`.
--
-- Cumple supabase-postgres-best-practices:
--   · PKs ordenadas por tiempo (id text time-ordered en crm_* preservando el 100 % de IDs KV).
--   · RLS optimizada con InitPlan: (select private.is_admin()).
--   · Índices keyset (server_updated_at, id) e índices parciales WHERE deleted_at IS NULL.
--   · Tablas append-only para pagos (crm_doc_payments), horas (crm_time_entries) y eventos (crm_doc_events).
--   · Funciones SECURITY DEFINER con search_path = '' y permisos mínimos.

-- ── 1. Helper de reloj autoritativo del servidor para sync delta ──

create or replace function private.touch_server_updated_at() returns trigger
language plpgsql set search_path = '' as $$
begin
  new.server_updated_at := clock_timestamp();
  return new;
end $$;

create or replace function private.crm_touch() returns trigger
language plpgsql set search_path = '' as $$
begin
  new.updated_at := now();
  new.server_updated_at := clock_timestamp();
  return new;
end $$;

-- ── 2. Tablas CRM (Negocio) ──

create table if not exists public.crm_sequences (
  series text primary key check (series ~ '^[A-Z]{3}-[0-9]{4}$'),
  last_num integer not null default 0 check (last_num >= 0),
  updated_at timestamptz not null default now()
);

create table if not exists public.crm_settings (
  id text primary key default 'default' check (id = 'default'),
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 400000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_customers (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  name text not null default '',
  company text not null default '',
  email text not null default '',
  phone text not null default '',
  currency text not null default 'USD',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_catalog (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  name text not null default '',
  price numeric(14, 2) not null default 0,
  currency text not null default 'USD',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_paytemplates (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  name text not null default '',
  method text not null default '',
  is_default boolean not null default false,
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_docs (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  type text not null check (type in ('invoice', 'quote', 'proposal', 'receipt')),
  status text not null default 'draft',
  number text not null default '',
  title text not null default '',
  customer_id text not null default '',
  project_id text not null default '',
  issue_date text not null default '',
  due_date text not null default '',
  valid_until text not null default '',
  currency text not null default 'USD',
  from_quote_id text not null default '',
  invoice_id text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 160000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

-- Pagos append-only por fila (evita que dos cobros offline se sobrescriban).
create table if not exists public.crm_doc_payments (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  doc_id text not null references public.crm_docs (id) on delete cascade,
  date text not null default '',
  amount numeric(14, 2) not null default 0,
  method text not null default '',
  note text not null default '',
  receipt_id text not null default '',
  rate numeric(18, 6),
  rate_base text not null default '',
  rate_source text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 20000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

-- Enlaces públicos /documento/#token (reemplaza crm:share:<token> de KV).
create table if not exists public.crm_doc_shares (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{32}$'),
  doc_id text not null references public.crm_docs (id) on delete cascade,
  salt text not null default '',
  password_hash text not null default '',
  expires_at timestamptz,
  revoked_at timestamptz,
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 20000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

-- Eventos públicos append-only: aperturas, firma aceptada y rechazo (reemplaza crm:pub:* y crm:sig:*).
create table if not exists public.crm_doc_events (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  doc_id text not null references public.crm_docs (id) on delete cascade,
  event_type text not null check (event_type in ('viewed', 'accepted', 'declined')),
  actor_name text not null default '',
  mode text not null default '',
  reason text not null default '',
  signature_path text not null default '',
  occurred_at timestamptz not null default now(),
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 40000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_projects (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  name text not null default '',
  code text not null default '',
  customer_id text not null default '',
  status text not null default 'pending',
  currency text not null default 'USD',
  budget numeric(14, 2) not null default 0,
  rate numeric(14, 2) not null default 0,
  start_date text not null default '',
  due_date text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_tasks (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  project_id text not null default '',
  parent_id text not null default '',
  num integer not null default 0,
  title text not null default '',
  status text not null default 'todo',
  priority text not null default '',
  due_date text not null default '',
  invoice_id text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

-- Entradas de tiempo append-only (cronómetro y registros manuales).
create table if not exists public.crm_time_entries (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  project_id text not null default '',
  task_id text not null default '',
  date text not null default '',
  minutes numeric(10, 2) not null default 0,
  running boolean not null default false,
  billable boolean not null default true,
  invoice_id text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 40000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_expenses (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  title text not null default '',
  amount numeric(14, 2) not null default 0,
  currency text not null default 'USD',
  date text not null default '',
  vendor_id text not null default '',
  category_id text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_vendors (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  name text not null default '',
  domain text not null default '',
  category_id text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 40000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_categories (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  name text not null default '',
  archived boolean not null default false,
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 40000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_pages (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  title text not null default '',
  parent_id text not null default '',
  project_id text not null default '',
  customer_id text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 200000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_leads (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  name text not null default '',
  company text not null default '',
  stage text not null default 'new',
  source text not null default 'other',
  value numeric(14, 2) not null default 0,
  currency text not null default 'USD',
  customer_id text not null default '',
  brand_id text not null default '',
  campaign_id text not null default '',
  post_id text not null default '',
  next_at text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_brands (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  name text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_campaigns (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  name text not null default '',
  brand_id text not null default '',
  status text not null default 'planned',
  start_date text not null default '',
  end_date text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

create table if not exists public.crm_posts (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  title text not null default '',
  brand_id text not null default '',
  campaign_id text not null default '',
  status text not null default 'idea',
  date text not null default '',
  data jsonb not null default '{}'::jsonb check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 80000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz
);

-- ── 3. Índices de consulta activa + Sync Keyset (server_updated_at, id) ──

create index if not exists crm_docs_customer_idx on public.crm_docs (customer_id) where deleted_at is null;
create index if not exists crm_docs_project_idx on public.crm_docs (project_id) where deleted_at is null;
create index if not exists crm_docs_type_status_idx on public.crm_docs (type, status) where deleted_at is null;
create index if not exists crm_doc_payments_doc_idx on public.crm_doc_payments (doc_id) where deleted_at is null;
create index if not exists crm_doc_shares_doc_idx on public.crm_doc_shares (doc_id) where deleted_at is null;
create index if not exists crm_doc_events_doc_idx on public.crm_doc_events (doc_id, occurred_at desc) where deleted_at is null;
create index if not exists crm_projects_customer_idx on public.crm_projects (customer_id) where deleted_at is null;
create index if not exists crm_tasks_project_idx on public.crm_tasks (project_id, status) where deleted_at is null;
create index if not exists crm_time_entries_project_idx on public.crm_time_entries (project_id, date desc) where deleted_at is null;
create index if not exists crm_time_entries_running_idx on public.crm_time_entries (running) where running = true and deleted_at is null;
create index if not exists crm_expenses_date_idx on public.crm_expenses (date desc) where deleted_at is null;
create index if not exists crm_pages_parent_idx on public.crm_pages (parent_id) where deleted_at is null;
create index if not exists crm_leads_stage_idx on public.crm_leads (stage) where deleted_at is null;
create index if not exists crm_leads_campaign_idx on public.crm_leads (campaign_id) where deleted_at is null and campaign_id <> '';
create index if not exists crm_posts_brand_date_idx on public.crm_posts (brand_id, date desc) where deleted_at is null;

-- RLS, grants, triggers de reloj e índices keyset en lote para todas las tablas crm_*.
do $$
declare
  t text;
  crm_tables text[] := array[
    'crm_settings', 'crm_customers', 'crm_catalog', 'crm_paytemplates',
    'crm_docs', 'crm_doc_payments', 'crm_doc_shares', 'crm_doc_events',
    'crm_projects', 'crm_tasks', 'crm_time_entries', 'crm_expenses',
    'crm_vendors', 'crm_categories', 'crm_pages', 'crm_leads',
    'crm_brands', 'crm_campaigns', 'crm_posts'
  ];
begin
  foreach t in array crm_tables loop
    execute format('create index if not exists %I on public.%I (server_updated_at, id)', t || '_sync_idx', t);
    execute format('drop trigger if exists %I on public.%I', t || '_touch', t);
    execute format('create trigger %I before insert or update on public.%I for each row execute function private.crm_touch()', t || '_touch', t);
    execute format('alter table public.%I enable row level security', t);
    execute format('revoke all on public.%I from anon, authenticated', t);
    execute format('grant select, insert, update, delete on public.%I to authenticated', t);
    execute format('grant all on public.%I to service_role', t);
    execute format('drop policy if exists "Estudio: todo" on public.%I', t);
    execute format(
      'create policy "Estudio: todo" on public.%I for all to authenticated using ((select private.is_admin())) with check ((select private.is_admin()))',
      t
    );
  end loop;
end $$;

alter table public.crm_sequences enable row level security;
revoke all on public.crm_sequences from anon, authenticated;
grant all on public.crm_sequences to service_role;

-- ── 4. Columnas de Sync Delta en tablas portal_* existentes ──

do $$
declare
  t text;
  portal_tables text[] := array[
    'portal_clients', 'portal_members', 'portal_posts', 'portal_content',
    'portal_resources', 'portal_tasks', 'portal_submissions', 'portal_work',
    'portal_metrics', 'portal_leads', 'portal_comments', 'portal_reports',
    'portal_projects', 'portal_documents', 'portal_meetings', 'portal_ratings',
    'portal_templates'
  ];
begin
  foreach t in array portal_tables loop
    if to_regclass('public.' || t) is not null then
      execute format('alter table public.%I add column if not exists server_updated_at timestamptz not null default clock_timestamp()', t);
      execute format('alter table public.%I add column if not exists deleted_at timestamptz', t);
      execute format('create index if not exists %I on public.%I (server_updated_at)', t || '_sync_idx', t);
      execute format('drop trigger if exists %I on public.%I', t || '_server_sync_touch', t);
      execute format(
        'create trigger %I before insert or update on public.%I for each row execute function private.touch_server_updated_at()',
        t || '_server_sync_touch', t
      );
    end if;
  end loop;
end $$;

-- ── 5. Numeración correlativa atómica (FAC-2026-0001) ──

create or replace function private.crm_next_doc_number(p_type text, p_issue_date text default '')
returns text
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_prefix text;
  v_year text;
  v_series text;
  v_next integer;
begin
  v_prefix := case p_type
    when 'invoice' then 'FAC'
    when 'quote' then 'COT'
    when 'receipt' then 'REC'
    when 'proposal' then 'PRO'
    else null
  end;
  if v_prefix is null then
    raise exception 'Tipo de documento no válido: %', p_type using errcode = '22023';
  end if;

  if p_issue_date ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' then
    v_year := left(p_issue_date, 4);
  else
    v_year := to_char(now() at time zone 'America/Caracas', 'YYYY');
  end if;
  v_series := v_prefix || '-' || v_year;

  insert into public.crm_sequences (series, last_num)
  values (v_series, 0)
  on conflict (series) do nothing;

  select last_num + 1 into v_next
  from public.crm_sequences
  where series = v_series
  for update;

  update public.crm_sequences
  set last_num = v_next, updated_at = now()
  where series = v_series;

  return v_series || '-' || lpad(v_next::text, 4, '0');
end $$;

revoke all on function private.crm_next_doc_number(text, text) from public, anon, authenticated;
grant execute on function private.crm_next_doc_number(text, text) to service_role;

create or replace function public.crm_issue_doc_number(p_doc_id text)
returns text
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_doc public.crm_docs%rowtype;
  v_num text;
begin
  if not (select private.is_admin()) then
    raise exception 'Solo el estudio puede numerar documentos.' using errcode = '42501';
  end if;

  select * into v_doc from public.crm_docs where id = p_doc_id for update;
  if not found then
    raise exception 'Documento no encontrado.' using errcode = 'P0002';
  end if;
  if v_doc.number <> '' then
    return v_doc.number;
  end if;

  v_num := private.crm_next_doc_number(v_doc.type, v_doc.issue_date);
  update public.crm_docs
  set number = v_num,
      data = jsonb_set(data, '{number}', to_jsonb(v_num), true)
  where id = p_doc_id;
  return v_num;
end $$;

revoke all on function public.crm_issue_doc_number(text) from public, anon;
grant execute on function public.crm_issue_doc_number(text) to authenticated, service_role;

-- ── 6. Trigger nativo Postgres: crm_doc_events -> portal_documents ──
-- Cuando el cliente abre, firma o rechaza en /documento/#token, portal_documents se actualiza en la misma transacción.

create or replace function private.crm_sync_event_to_portal() returns trigger
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_status text;
  v_locked boolean;
begin
  v_status := case new.event_type
    when 'accepted' then 'accepted'
    when 'declined' then 'declined'
    when 'viewed' then 'viewed'
    else null
  end;
  if v_status is null then
    return new;
  end if;

  v_locked := (new.event_type = 'accepted');

  update public.portal_documents
  set status = case
        when v_status = 'viewed' and status in ('accepted', 'declined', 'paid', 'void') then status
        else v_status
      end,
      locked = locked or v_locked,
      updated_at = now()
  where crm_doc_id = new.doc_id;

  return new;
end $$;

revoke all on function private.crm_sync_event_to_portal() from public, anon, authenticated;

drop trigger if exists crm_doc_events_portal_bridge on public.crm_doc_events;
create trigger crm_doc_events_portal_bridge
  after insert on public.crm_doc_events
  for each row execute function private.crm_sync_event_to_portal();

-- ── 7. RPC de Pull Delta unificado (una sola ronda HTTP para Windows y Android) ──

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
    'crm_settings', 'crm_customers', 'crm_catalog', 'crm_paytemplates',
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

-- ── 7B. RPC de Push Delta transaccional (_outbox -> Postgres, máx. 100 ops por lote) ──

create or replace function public.crm_sync_push(p_ops jsonb)
returns jsonb
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_op jsonb;
  v_table text;
  v_action text;
  v_id text;
  v_row jsonb;
  v_data jsonb;
  v_results jsonb := '[]'::jsonb;
  v_locked boolean;
  v_existing public.crm_docs%rowtype;
  v_num text;
  v_allowed text[] := array[
    'crm_settings', 'crm_customers', 'crm_catalog', 'crm_paytemplates',
    'crm_docs', 'crm_doc_payments', 'crm_doc_shares', 'crm_doc_events',
    'crm_projects', 'crm_tasks', 'crm_time_entries', 'crm_expenses',
    'crm_vendors', 'crm_categories', 'crm_pages', 'crm_leads',
    'crm_brands', 'crm_campaigns', 'crm_posts'
  ];
begin
  if not (select private.is_admin()) then
    raise exception 'Acceso restringido al estudio.' using errcode = '42501';
  end if;
  if jsonb_typeof(p_ops) <> 'array' or jsonb_array_length(p_ops) > 100 then
    raise exception 'Lote de sincronización no válido (máximo 100 operaciones).' using errcode = '22023';
  end if;

  for v_op in select value from jsonb_array_elements(p_ops) loop
    v_table := coalesce(v_op ->> 'table', '');
    v_action := coalesce(v_op ->> 'op', 'upsert');
    v_id := coalesce(v_op ->> 'id', v_op -> 'row' ->> 'id', '');
    v_row := coalesce(v_op -> 'row', '{}'::jsonb);
    v_data := case when jsonb_typeof(v_row -> 'data') = 'object' then v_row -> 'data' else v_row end;

    if not (v_table = any(v_allowed)) then
      raise exception 'Tabla no permitida en sync: %', v_table using errcode = '42501';
    end if;
    if v_id = '' then
      raise exception 'Falta id en operación sobre %', v_table using errcode = '22023';
    end if;

    if v_action = 'delete' then
      execute format('update public.%I set deleted_at = now() where id = $1', v_table) using v_id;
      v_results := v_results || jsonb_build_array(jsonb_build_object('table', v_table, 'id', v_id, 'op', 'delete', 'ok', true));
      continue;
    end if;

    if v_table = 'crm_settings' then
      insert into public.crm_settings (id, data, deleted_at)
      values ('default', v_data, null)
      on conflict (id) do update set data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_customers' then
      insert into public.crm_customers (id, name, company, email, phone, currency, data, deleted_at)
      values (v_id, coalesce(v_data->>'name',''), coalesce(v_data->>'company',''), coalesce(v_data->>'email',''), coalesce(v_data->>'phone',''), coalesce(nullif(v_data->>'currency',''),'USD'), v_data, null)
      on conflict (id) do update set name = excluded.name, company = excluded.company, email = excluded.email, phone = excluded.phone, currency = excluded.currency, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_catalog' then
      insert into public.crm_catalog (id, name, price, currency, data, deleted_at)
      values (v_id, coalesce(v_data->>'name',''), coalesce((v_data->>'price')::numeric, 0), coalesce(nullif(v_data->>'currency',''),'USD'), v_data, null)
      on conflict (id) do update set name = excluded.name, price = excluded.price, currency = excluded.currency, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_paytemplates' then
      insert into public.crm_paytemplates (id, name, method, is_default, data, deleted_at)
      values (v_id, coalesce(v_data->>'name',''), coalesce(v_data->>'method',''), coalesce((v_data->>'isDefault')::boolean, false), v_data, null)
      on conflict (id) do update set name = excluded.name, method = excluded.method, is_default = excluded.is_default, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_docs' then
      select * into v_existing from public.crm_docs where id = v_id for update;
      select exists(select 1 from public.crm_doc_events where doc_id = v_id and event_type = 'accepted' and deleted_at is null) into v_locked;
      if found and v_locked and v_existing.type in ('quote', 'proposal') then
        update public.crm_docs
        set status = coalesce(nullif(v_data->>'status',''), status),
            invoice_id = coalesce(v_data->>'invoiceId', invoice_id),
            project_id = coalesce(v_data->>'projectId', project_id),
            data = data || jsonb_build_object(
              'status', coalesce(nullif(v_data->>'status',''), status),
              'invoiceId', coalesce(v_data->>'invoiceId', invoice_id),
              'projectId', coalesce(v_data->>'projectId', project_id)
            )
        where id = v_id;
        v_results := v_results || jsonb_build_array(jsonb_build_object('table', v_table, 'id', v_id, 'op', 'upsert', 'locked', true, 'number', v_existing.number));
        continue;
      end if;

      v_num := coalesce(nullif(v_existing.number, ''), coalesce(v_data->>'number', ''));
      if v_num = '' and coalesce(v_data->>'status', 'draft') <> 'draft' then
        v_num := private.crm_next_doc_number(coalesce(v_data->>'type', 'invoice'), coalesce(v_data->>'issueDate', ''));
        v_data := jsonb_set(v_data, '{number}', to_jsonb(v_num), true);
      end if;

      insert into public.crm_docs (id, type, status, number, title, customer_id, project_id, issue_date, due_date, valid_until, currency, from_quote_id, invoice_id, data, deleted_at)
      values (
        v_id,
        coalesce(nullif(v_data->>'type',''),'invoice'),
        coalesce(nullif(v_data->>'status',''),'draft'),
        v_num,
        coalesce(v_data->>'title',''),
        coalesce(v_data->>'customerId',''),
        coalesce(v_data->>'projectId',''),
        coalesce(v_data->>'issueDate',''),
        coalesce(v_data->>'dueDate',''),
        coalesce(v_data->>'validUntil',''),
        coalesce(nullif(v_data->>'currency',''),'USD'),
        coalesce(v_data->>'fromQuoteId',''),
        coalesce(v_data->>'invoiceId',''),
        v_data,
        null
      )
      on conflict (id) do update set
        type = excluded.type, status = excluded.status, number = excluded.number, title = excluded.title,
        customer_id = excluded.customer_id, project_id = excluded.project_id, issue_date = excluded.issue_date,
        due_date = excluded.due_date, valid_until = excluded.valid_until, currency = excluded.currency,
        from_quote_id = excluded.from_quote_id, invoice_id = excluded.invoice_id, data = excluded.data, deleted_at = null;
      v_results := v_results || jsonb_build_array(jsonb_build_object('table', v_table, 'id', v_id, 'op', 'upsert', 'number', v_num, 'ok', true));
      continue;
    elsif v_table = 'crm_doc_payments' then
      insert into public.crm_doc_payments (id, doc_id, date, amount, method, note, receipt_id, rate, rate_base, rate_source, data, deleted_at)
      values (
        v_id, coalesce(v_row->>'doc_id', v_data->>'docId'), coalesce(v_data->>'date',''),
        coalesce((v_data->>'amount')::numeric, 0), coalesce(v_data->>'method',''), coalesce(v_data->>'note',''),
        coalesce(v_data->>'receiptId',''), nullif(v_data->>'rate','')::numeric,
        coalesce(v_data->>'rateBase',''), coalesce(v_data->>'rateSource',''), v_data, null
      )
      on conflict (id) do update set
        date = excluded.date, amount = excluded.amount, method = excluded.method, note = excluded.note,
        receipt_id = excluded.receipt_id, rate = excluded.rate, rate_base = excluded.rate_base,
        rate_source = excluded.rate_source, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_doc_shares' then
      insert into public.crm_doc_shares (id, doc_id, salt, password_hash, expires_at, revoked_at, data, deleted_at)
      values (
        v_id, coalesce(v_row->>'doc_id', v_data->>'docId'), coalesce(v_row->>'salt', v_data->>'salt', ''),
        coalesce(v_row->>'password_hash', v_data->>'hash', ''),
        nullif(v_row->>'expires_at','')::timestamptz, nullif(v_row->>'revoked_at','')::timestamptz, v_data, null
      )
      on conflict (id) do update set
        expires_at = excluded.expires_at, revoked_at = excluded.revoked_at, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_doc_events' then
      insert into public.crm_doc_events (id, doc_id, event_type, actor_name, mode, reason, signature_path, occurred_at, data, deleted_at)
      values (
        v_id, coalesce(v_row->>'doc_id', v_data->>'docId'), coalesce(v_row->>'event_type', v_data->>'eventType', 'viewed'),
        coalesce(v_row->>'actor_name', v_data->>'name', ''), coalesce(v_row->>'mode', v_data->>'mode', ''),
        coalesce(v_row->>'reason', v_data->>'reason', ''), coalesce(v_row->>'signature_path', ''),
        coalesce(nullif(v_row->>'occurred_at','')::timestamptz, now()), v_data, null
      )
      on conflict (id) do nothing;
    elsif v_table = 'crm_projects' then
      insert into public.crm_projects (id, name, code, customer_id, status, currency, budget, rate, start_date, due_date, data, deleted_at)
      values (
        v_id, coalesce(v_data->>'name',''), coalesce(v_data->>'code',''), coalesce(v_data->>'customerId',''),
        coalesce(nullif(v_data->>'status',''),'pending'), coalesce(nullif(v_data->>'currency',''),'USD'),
        coalesce((v_data->>'budget')::numeric, 0), coalesce((v_data->>'rate')::numeric, 0),
        coalesce(v_data->>'startDate',''), coalesce(v_data->>'dueDate',''), v_data, null
      )
      on conflict (id) do update set
        name = excluded.name, code = excluded.code, customer_id = excluded.customer_id, status = excluded.status,
        currency = excluded.currency, budget = excluded.budget, rate = excluded.rate, start_date = excluded.start_date,
        due_date = excluded.due_date, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_tasks' then
      insert into public.crm_tasks (id, project_id, parent_id, num, title, status, priority, due_date, invoice_id, data, deleted_at)
      values (
        v_id, coalesce(v_data->>'projectId',''), coalesce(v_data->>'parentId',''), coalesce((v_data->>'num')::integer, 0),
        coalesce(v_data->>'title',''), coalesce(nullif(v_data->>'status',''),'todo'), coalesce(v_data->>'priority',''),
        coalesce(v_data->>'dueDate',''), coalesce(v_data->>'invoiceId',''), v_data, null
      )
      on conflict (id) do update set
        project_id = excluded.project_id, parent_id = excluded.parent_id, num = excluded.num, title = excluded.title,
        status = excluded.status, priority = excluded.priority, due_date = excluded.due_date, invoice_id = excluded.invoice_id,
        data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_time_entries' then
      insert into public.crm_time_entries (id, project_id, task_id, date, minutes, running, billable, invoice_id, data, deleted_at)
      values (
        v_id, coalesce(v_data->>'projectId',''), coalesce(v_data->>'taskId',''), coalesce(v_data->>'date',''),
        coalesce((v_data->>'minutes')::numeric, 0), coalesce((v_data->>'running')::boolean, false),
        coalesce((v_data->>'billable')::boolean, true), coalesce(v_data->>'invoiceId',''), v_data, null
      )
      on conflict (id) do update set
        project_id = excluded.project_id, task_id = excluded.task_id, date = excluded.date, minutes = excluded.minutes,
        running = excluded.running, billable = excluded.billable, invoice_id = excluded.invoice_id, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_expenses' then
      insert into public.crm_expenses (id, title, amount, currency, date, vendor_id, category_id, data, deleted_at)
      values (
        v_id, coalesce(v_data->>'title',''), coalesce((v_data->>'amount')::numeric, 0),
        coalesce(nullif(v_data->>'currency',''),'USD'), coalesce(v_data->>'date',''),
        coalesce(v_data->>'vendorId',''), coalesce(v_data->>'categoryId',''), v_data, null
      )
      on conflict (id) do update set
        title = excluded.title, amount = excluded.amount, currency = excluded.currency, date = excluded.date,
        vendor_id = excluded.vendor_id, category_id = excluded.category_id, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_vendors' then
      insert into public.crm_vendors (id, name, domain, category_id, data, deleted_at)
      values (v_id, coalesce(v_data->>'name',''), coalesce(v_data->>'domain',''), coalesce(v_data->>'categoryId',''), v_data, null)
      on conflict (id) do update set name = excluded.name, domain = excluded.domain, category_id = excluded.category_id, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_categories' then
      insert into public.crm_categories (id, name, archived, data, deleted_at)
      values (v_id, coalesce(v_data->>'name',''), coalesce((v_data->>'archived')::boolean, false), v_data, null)
      on conflict (id) do update set name = excluded.name, archived = excluded.archived, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_pages' then
      insert into public.crm_pages (id, title, parent_id, project_id, customer_id, data, deleted_at)
      values (v_id, coalesce(v_data->>'title',''), coalesce(v_data->>'parentId',''), coalesce(v_data->>'projectId',''), coalesce(v_data->>'customerId',''), v_data, null)
      on conflict (id) do update set title = excluded.title, parent_id = excluded.parent_id, project_id = excluded.project_id, customer_id = excluded.customer_id, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_leads' then
      insert into public.crm_leads (id, name, company, stage, source, value, currency, customer_id, brand_id, campaign_id, post_id, next_at, data, deleted_at)
      values (
        v_id, coalesce(v_data->>'name',''), coalesce(v_data->>'company',''), coalesce(nullif(v_data->>'stage',''),'new'),
        coalesce(nullif(v_data->>'source',''),'other'), coalesce((v_data->>'value')::numeric, 0),
        coalesce(nullif(v_data->>'currency',''),'USD'), coalesce(v_data->>'customerId',''),
        coalesce(v_data->>'brandId',''), coalesce(v_data->>'campaignId',''), coalesce(v_data->>'postId',''),
        coalesce(v_data->>'nextAt',''), v_data, null
      )
      on conflict (id) do update set
        name = excluded.name, company = excluded.company, stage = excluded.stage, source = excluded.source,
        value = excluded.value, currency = excluded.currency, customer_id = excluded.customer_id,
        brand_id = excluded.brand_id, campaign_id = excluded.campaign_id, post_id = excluded.post_id,
        next_at = excluded.next_at, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_brands' then
      insert into public.crm_brands (id, name, data, deleted_at)
      values (v_id, coalesce(v_data->>'name',''), v_data, null)
      on conflict (id) do update set name = excluded.name, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_campaigns' then
      insert into public.crm_campaigns (id, name, brand_id, status, start_date, end_date, data, deleted_at)
      values (
        v_id, coalesce(v_data->>'name',''), coalesce(v_data->>'brandId',''), coalesce(nullif(v_data->>'status',''),'planned'),
        coalesce(v_data->>'start',''), coalesce(v_data->>'end',''), v_data, null
      )
      on conflict (id) do update set
        name = excluded.name, brand_id = excluded.brand_id, status = excluded.status,
        start_date = excluded.start_date, end_date = excluded.end_date, data = excluded.data, deleted_at = null;
    elsif v_table = 'crm_posts' then
      insert into public.crm_posts (id, title, brand_id, campaign_id, status, date, data, deleted_at)
      values (
        v_id, coalesce(v_data->>'title',''), coalesce(v_data->>'brandId',''), coalesce(v_data->>'campaignId',''),
        coalesce(nullif(v_data->>'status',''),'idea'), coalesce(v_data->>'date',''), v_data, null
      )
      on conflict (id) do update set
        title = excluded.title, brand_id = excluded.brand_id, campaign_id = excluded.campaign_id,
        status = excluded.status, date = excluded.date, data = excluded.data, deleted_at = null;
    end if;

    v_results := v_results || jsonb_build_array(jsonb_build_object('table', v_table, 'id', v_id, 'op', 'upsert', 'ok', true));
  end loop;

  return jsonb_build_object('server_time', clock_timestamp(), 'results', v_results);
end $$;

revoke all on function public.crm_sync_push(jsonb) from public, anon;
grant execute on function public.crm_sync_push(jsonb) to authenticated, service_role;

-- ── 8. Bucket privado `negocio` en Supabase Storage (reemplaza crm:file:*) ──

insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values (
  'negocio',
  'negocio',
  false,
  10485760,
  array['image/png', 'image/jpeg', 'image/webp', 'application/pdf']
)
on conflict (id) do update
set public = false,
    file_size_limit = 10485760,
    allowed_mime_types = array['image/png', 'image/jpeg', 'image/webp', 'application/pdf'];

drop policy if exists "Estudio: archivos negocio" on storage.objects;
create policy "Estudio: archivos negocio" on storage.objects
  for all to authenticated
  using (bucket_id = 'negocio' and (select private.is_admin()))
  with check (bucket_id = 'negocio' and (select private.is_admin()));

-- ── 9. Publicación Realtime para pings de delta en Windows y Android ──

do $$
declare
  t text;
  rt_tables text[] := array[
    'crm_settings', 'crm_customers', 'crm_docs', 'crm_doc_payments',
    'crm_doc_events', 'crm_projects', 'crm_tasks', 'crm_time_entries',
    'crm_expenses', 'crm_pages', 'crm_leads', 'crm_brands',
    'crm_campaigns', 'crm_posts'
  ];
begin
  foreach t in array rt_tables loop
    if not exists (
      select 1 from pg_publication_tables
      where pubname = 'supabase_realtime' and schemaname = 'public' and tablename = t
    ) then
      execute format('alter publication supabase_realtime add table public.%I', t);
    end if;
  end loop;
end $$;
