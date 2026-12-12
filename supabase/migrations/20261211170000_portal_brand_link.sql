-- Un portal por marca: cada portal puede apuntar a la marca de Marketing (crm_brands.id) para la
-- que se creó. Así el escritorio enseña qué marcas tienen portal, crea el de una marca nueva con
-- sus datos y los accesos se dan por marca (quien trabaja solo para una marca entra solo en su
-- portal). Es opcional: los portales de antes siguen igual.

alter table public.portal_clients add column if not exists crm_brand_id text;

create index if not exists portal_clients_crm_brand_idx on public.portal_clients (crm_brand_id) where crm_brand_id is not null and deleted_at is null;
