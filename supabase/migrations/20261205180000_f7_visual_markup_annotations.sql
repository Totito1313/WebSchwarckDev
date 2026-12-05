-- Fase 4 — Cápsula F7: Revisión Visual Anotada (Markup sobre piezas de imagen y video)
-- Sigue supabase-postgres-best-practices: RLS InitPlan, server_updated_at, soft-delete, índices parciales.

CREATE TABLE IF NOT EXISTS public.portal_content_annotations (
  id text PRIMARY KEY,
  content_id text NOT NULL,
  client_id text NOT NULL DEFAULT '',
  asset_idx integer NOT NULL DEFAULT 0 CHECK (asset_idx >= 0),
  x numeric(6,4) NOT NULL CHECK (x >= 0 AND x <= 1),
  y numeric(6,4) NOT NULL CHECK (y >= 0 AND y <= 1),
  timestamp_ms integer CHECK (timestamp_ms IS NULL OR timestamp_ms >= 0),
  author text NOT NULL DEFAULT 'Estudio',
  note text NOT NULL,
  resolved boolean NOT NULL DEFAULT false,
  created_at timestamptz NOT NULL DEFAULT now(),
  server_updated_at timestamptz NOT NULL DEFAULT now(),
  deleted_at timestamptz
);

ALTER TABLE public.portal_content_annotations ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS portal_content_annotations_admin_all ON public.portal_content_annotations;
CREATE POLICY portal_content_annotations_admin_all ON public.portal_content_annotations
  FOR ALL TO authenticated
  USING ((SELECT private.is_admin()))
  WITH CHECK ((SELECT private.is_admin()));

CREATE INDEX IF NOT EXISTS idx_portal_content_annotations_sync
  ON public.portal_content_annotations (server_updated_at, id);

CREATE INDEX IF NOT EXISTS idx_portal_content_annotations_content_open
  ON public.portal_content_annotations (content_id, asset_idx)
  WHERE deleted_at IS NULL AND NOT resolved;

DROP TRIGGER IF EXISTS trg_portal_content_annotations_srv_ts ON public.portal_content_annotations;
CREATE TRIGGER trg_portal_content_annotations_srv_ts
  BEFORE INSERT OR UPDATE ON public.portal_content_annotations
  FOR EACH ROW EXECUTE FUNCTION private.touch_server_updated_at();

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_publication_tables
    WHERE pubname = 'supabase_realtime' AND tablename = 'portal_content_annotations'
  ) THEN
    ALTER PUBLICATION supabase_realtime ADD TABLE public.portal_content_annotations;
  END IF;
END $$;
