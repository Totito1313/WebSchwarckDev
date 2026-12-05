-- Fase 4 — Cápsula F3: Centro de Notificaciones Unificado + Modo Turno / No Molestar
-- Sigue supabase-postgres-best-practices: RLS InitPlan, server_updated_at, soft-delete, índices parciales.

CREATE TABLE IF NOT EXISTS public.studio_notifications (
  id text PRIMARY KEY,
  urgency text NOT NULL DEFAULT 'today' CHECK (urgency IN ('urgent', 'today', 'recent')),
  kind text NOT NULL DEFAULT 'system',
  title text NOT NULL,
  body text NOT NULL DEFAULT '',
  entity_table text,
  entity_id text,
  read_at timestamptz,
  dismissed_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT now(),
  server_updated_at timestamptz NOT NULL DEFAULT now(),
  deleted_at timestamptz
);

ALTER TABLE public.studio_notifications ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS studio_notifications_admin_all ON public.studio_notifications;
CREATE POLICY studio_notifications_admin_all ON public.studio_notifications
  FOR ALL TO authenticated
  USING ((SELECT private.is_admin()))
  WITH CHECK ((SELECT private.is_admin()));

CREATE INDEX IF NOT EXISTS idx_studio_notifications_sync
  ON public.studio_notifications (server_updated_at, id);

CREATE INDEX IF NOT EXISTS idx_studio_notifications_active
  ON public.studio_notifications (urgency, created_at DESC)
  WHERE deleted_at IS NULL AND dismissed_at IS NULL;

DROP TRIGGER IF EXISTS trg_studio_notifications_srv_ts ON public.studio_notifications;
CREATE TRIGGER trg_studio_notifications_srv_ts
  BEFORE INSERT OR UPDATE ON public.studio_notifications
  FOR EACH ROW EXECUTE FUNCTION private.touch_server_updated_at();

-- Preferencias de horario silencioso ("No molestar / Turno") sincronizadas entre Android y Windows
ALTER TABLE public.crm_settings
  ADD COLUMN IF NOT EXISTS quiet_hours jsonb NOT NULL DEFAULT
    '{"enabled":false,"pausedUntil":null,"start":"20:00","end":"09:00","weekends":false,"allowUrgent":true,"tz":"America/Caracas"}'::jsonb;

-- Activar Realtime para sincronización instantánea entre dispositivos
DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_publication_tables
    WHERE pubname = 'supabase_realtime' AND tablename = 'studio_notifications'
  ) THEN
    ALTER PUBLICATION supabase_realtime ADD TABLE public.studio_notifications;
  END IF;
END $$;
