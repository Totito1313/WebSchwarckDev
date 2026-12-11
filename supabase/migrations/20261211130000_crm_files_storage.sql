-- Archivos de Negocio en Supabase Storage (11 de diciembre de 2026)
--
-- Todo archivo de Negocio vive en un bucket privado de Supabase y tiene su fila en
-- `public.crm_files`. La fila que lo usa (un gasto, una marca, un documento, una página)
-- guarda la referencia `{ id, bucket, path, type, name, size }`: nunca un enlace firmado,
-- porque caduca. Quien quiera verlo (escritorio, web, app del teléfono) pide un enlace
-- firmado a Storage con su sesión (`POST /storage/v1/object/sign/{bucket}/{path}`).
--
-- Tres buckets, todos privados y solo para el estudio (`private.is_admin()`):
--   · negocio          recibos, fotos, logos, documentos y piezas de marca, archivos de
--                      páginas y del portal de Negocio. Rutas `{kind}/{yyyy}/{mm}/{id}.{ext}`
--                      o `{kind}/{dueño}/{id}.{ext}` cuando pertenece a una fila.
--   · negocio-exports  lo que se genera: PDF de facturas, cotizaciones, recibos, estados de
--                      cuenta y propuestas (`docs/{docId}/{id}.pdf`), CSV y hojas
--                      (`exports/{yyyy}/{mm}/{id}-{nombre}`).
--   · negocio-backups  copias de seguridad completas de Negocio
--                      (`backups/{yyyy}/{mm}/{fecha}-{equipo}.json`).
--
-- `crm_files` no entra en `crm_sync_pull`/`crm_sync_push` (el hilo de Espacios los está
-- cambiando): cada cliente la lee por PostgREST con el mismo cursor
-- `server_updated_at` y `deleted_at` como lápida. Va en Realtime como las demás.

-- ── 1. Buckets ──

insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values
  ('negocio', 'negocio', false, 52428800, array[
    'image/png', 'image/jpeg', 'image/webp', 'image/gif', 'image/avif', 'image/heic', 'image/svg+xml',
    'application/pdf',
    'video/mp4', 'video/webm', 'video/quicktime',
    'audio/mpeg', 'audio/mp4', 'audio/webm', 'audio/ogg', 'audio/wav',
    'font/ttf', 'font/otf', 'font/woff', 'font/woff2',
    'application/zip', 'text/plain', 'text/csv',
    'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    'application/vnd.openxmlformats-officedocument.presentationml.presentation'
  ]),
  ('negocio-exports', 'negocio-exports', false, 52428800, array[
    'application/pdf', 'text/csv', 'application/json', 'application/zip', 'image/png',
    'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
  ]),
  ('negocio-backups', 'negocio-backups', false, 52428800, array[
    'application/json', 'application/gzip', 'application/zip', 'application/octet-stream'
  ])
on conflict (id) do update
set public = excluded.public,
    file_size_limit = excluded.file_size_limit,
    allowed_mime_types = excluded.allowed_mime_types;

drop policy if exists "Estudio: archivos negocio" on storage.objects;
create policy "Estudio: archivos negocio" on storage.objects
  for all to authenticated
  using (bucket_id in ('negocio', 'negocio-exports', 'negocio-backups') and (select private.is_admin()))
  with check (bucket_id in ('negocio', 'negocio-exports', 'negocio-backups') and (select private.is_admin()));

-- ── 2. Índice de archivos ──

create table if not exists public.crm_files (
  id text primary key check (id ~ '^[A-Za-z0-9_-]{6,64}$'),
  bucket text not null check (bucket in ('negocio', 'negocio-exports', 'negocio-backups')),
  path text not null check (length(path) between 3 and 512 and path !~ '(^/|\.\.)'),
  name text not null default '' check (length(name) <= 300),
  mime text not null default 'application/octet-stream' check (length(mime) <= 120),
  size_bytes bigint not null default 0 check (size_bytes >= 0),
  sha256 text not null default '' check (sha256 = '' or sha256 ~ '^[0-9a-f]{64}$'),
  kind text not null default 'other' check (kind in (
    'receipt', 'photo', 'logo', 'brand_asset', 'page_asset', 'portal_asset',
    'attachment', 'doc_pdf', 'export', 'backup', 'other'
  )),
  owner_table text check (owner_table is null or owner_table ~ '^(crm|portal)_[a-z_]{2,40}$'),
  owner_id text check (owner_id is null or length(owner_id) <= 64),
  space_id text check (space_id is null or length(space_id) <= 64),
  meta jsonb not null default '{}'::jsonb check (jsonb_typeof(meta) = 'object' and pg_column_size(meta) < 40000),
  created_by uuid default auth.uid(),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  server_updated_at timestamptz not null default clock_timestamp(),
  deleted_at timestamptz,
  unique (bucket, path)
);

comment on table public.crm_files is
  'Archivos de Negocio en Storage. La fila dueña guarda { id, bucket, path, type, name, size }; los enlaces se firman al leerlos.';

create index if not exists crm_files_sync_idx on public.crm_files (server_updated_at, id);
create index if not exists crm_files_owner_idx on public.crm_files (owner_table, owner_id) where deleted_at is null;
create index if not exists crm_files_kind_idx on public.crm_files (kind, created_at desc) where deleted_at is null;
create index if not exists crm_files_created_by_idx on public.crm_files (created_by);

drop trigger if exists crm_files_touch on public.crm_files;
create trigger crm_files_touch before insert or update on public.crm_files
  for each row execute function private.crm_touch();

alter table public.crm_files enable row level security;
revoke all on public.crm_files from anon, authenticated;
grant select, insert, update, delete on public.crm_files to authenticated;
grant all on public.crm_files to service_role;

drop policy if exists "Estudio: todo" on public.crm_files;
create policy "Estudio: todo" on public.crm_files
  for all to authenticated
  using ((select private.is_admin()))
  with check ((select private.is_admin()));

-- ── 3. Realtime ──

do $$
begin
  if not exists (
    select 1 from pg_publication_tables
    where pubname = 'supabase_realtime' and schemaname = 'public' and tablename = 'crm_files'
  ) then
    alter publication supabase_realtime add table public.crm_files;
  end if;
end $$;
