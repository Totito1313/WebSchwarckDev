-- Chat del portal en la app: canal directo, reuniones, fotos, menciones y «visto».
--
-- · El canal directo (target 'portal', target_id = el portal) y los hilos de una reunión
--   ('meeting') se suman a los de siempre (pieza, petición, anuncio y trabajo).
-- · Un mensaje puede llevar fotos (attachments: rutas del bucket «portal») y menciones de
--   cosas del proyecto (refs: { target, id, title }). El texto sigue siendo el mensaje: la web,
--   que solo lee body, ve «Foto adjunta» o «Sobre «…»» cuando no se escribió nada.
-- · portal_chat_reads guarda hasta dónde leyó cada persona cada hilo, para mostrar «Visto» al
--   otro lado; la app lo escucha en tiempo real.
-- · Los miembros suben las fotos del chat a <portal>/chat/<su usuario>/…

alter table public.portal_comments drop constraint portal_comments_target_check;
alter table public.portal_comments add constraint portal_comments_target_check
  check (target in ('content', 'task', 'post', 'work', 'portal', 'meeting'));

alter table public.portal_comments
  add column attachments jsonb not null default '[]'::jsonb,
  add column refs jsonb not null default '[]'::jsonb;

create table public.portal_chat_reads (
  client_id uuid not null references public.portal_clients (id) on delete cascade,
  user_id uuid not null default auth.uid() references auth.users (id) on delete cascade,
  thread text not null check (char_length(thread) between 1 and 120),
  from_studio boolean not null default false,
  read_at timestamptz not null default now(),
  primary key (user_id, client_id, thread)
);
create index portal_chat_reads_client_idx on public.portal_chat_reads (client_id, thread);

alter table public.portal_chat_reads enable row level security;
revoke all on public.portal_chat_reads from anon;
grant select, insert, update on public.portal_chat_reads to authenticated;
grant all on public.portal_chat_reads to service_role;

create policy "Estudio: todo" on public.portal_chat_reads for all to authenticated
  using ((select private.is_admin())) with check ((select private.is_admin()));
create policy "Miembros ven lo leído en su portal" on public.portal_chat_reads for select to authenticated
  using ((select private.is_member(client_id)));
create policy "Cada quien marca lo que leyó" on public.portal_chat_reads for insert to authenticated
  with check ((select private.is_member(client_id)) and user_id = (select auth.uid()) and from_studio = false);
create policy "Cada quien actualiza lo que leyó" on public.portal_chat_reads for update to authenticated
  using (user_id = (select auth.uid()))
  with check ((select private.is_member(client_id)) and user_id = (select auth.uid()) and from_studio = false);

alter publication supabase_realtime add table public.portal_chat_reads;

-- Archivos: además de entregas, perfil y recursos (con permiso), las fotos del chat.
alter policy "Miembros suben sus entregas" on storage.objects
  with check (
    bucket_id = 'portal'
    and (select private.member_of_path(name))
    and (storage.foldername(name))[3] = (select auth.uid())::text
    and (
      (storage.foldername(name))[2] = any (array['entregas', 'perfil', 'chat'])
      or ((storage.foldername(name))[2] = 'recursos' and (select private.perm(split_part(name, '/', 1)::uuid, 'resources.upload')))
    )
  );
