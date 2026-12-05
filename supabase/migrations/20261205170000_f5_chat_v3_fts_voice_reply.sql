-- Fase 4 — Cápsula F5: Chat v3 (Notas de voz, Respuestas/Reply, búsqueda FTS y Mensaje -> Tarea)
-- Sigue supabase-postgres-best-practices: columnas aditivas idempotentes, índice parcial y GIN FTS en español.

ALTER TABLE public.portal_comments
  ADD COLUMN IF NOT EXISTS reply_to_id uuid REFERENCES public.portal_comments(id) ON DELETE SET NULL,
  ADD COLUMN IF NOT EXISTS audio_path text,
  ADD COLUMN IF NOT EXISTS duration_ms integer CHECK (duration_ms IS NULL OR duration_ms >= 0),
  ADD COLUMN IF NOT EXISTS converted_task_id text;

CREATE INDEX IF NOT EXISTS idx_portal_comments_reply
  ON public.portal_comments (reply_to_id)
  WHERE reply_to_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_portal_comments_fts_es
  ON public.portal_comments
  USING gin (to_tsvector('spanish', coalesce(body, '')));
