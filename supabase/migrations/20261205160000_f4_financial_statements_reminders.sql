-- Fase 4 — Cápsula F4: Portal Financiero, Estado de Cuenta y Recordatorios USD / VES
-- Sigue supabase-postgres-best-practices: RLS InitPlan, security_invoker en vistas, server_updated_at, soft-delete.

ALTER TABLE public.crm_settings
  ADD COLUMN IF NOT EXISTS bcv_rate numeric(14,4) NOT NULL DEFAULT 52.4000;

CREATE TABLE IF NOT EXISTS public.crm_payment_reminders (
  id text PRIMARY KEY,
  doc_id text REFERENCES public.crm_docs(id) ON DELETE SET NULL,
  customer_id text NOT NULL REFERENCES public.crm_customers(id) ON DELETE CASCADE,
  channel text NOT NULL DEFAULT 'whatsapp' CHECK (channel IN ('whatsapp', 'email', 'portal')),
  amount_usd numeric(14,2) NOT NULL DEFAULT 0,
  bcv_rate numeric(14,4) NOT NULL DEFAULT 0,
  amount_ves numeric(18,2) NOT NULL DEFAULT 0,
  message text NOT NULL DEFAULT '',
  sent_at timestamptz NOT NULL DEFAULT now(),
  server_updated_at timestamptz NOT NULL DEFAULT now(),
  deleted_at timestamptz
);

ALTER TABLE public.crm_payment_reminders ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS crm_payment_reminders_admin_all ON public.crm_payment_reminders;
CREATE POLICY crm_payment_reminders_admin_all ON public.crm_payment_reminders
  FOR ALL TO authenticated
  USING ((SELECT private.is_admin()))
  WITH CHECK ((SELECT private.is_admin()));

CREATE INDEX IF NOT EXISTS idx_crm_payment_reminders_sync
  ON public.crm_payment_reminders (server_updated_at, id);

CREATE INDEX IF NOT EXISTS idx_crm_payment_reminders_customer
  ON public.crm_payment_reminders (customer_id, sent_at DESC)
  WHERE deleted_at IS NULL;

DROP TRIGGER IF EXISTS trg_crm_payment_reminders_srv_ts ON public.crm_payment_reminders;
CREATE TRIGGER trg_crm_payment_reminders_srv_ts
  BEFORE INSERT OR UPDATE ON public.crm_payment_reminders
  FOR EACH ROW EXECUTE FUNCTION private.touch_server_updated_at();

-- Vista de estado de cuenta por cliente (security_invoker respeta RLS del usuario autenticado)
CREATE OR REPLACE VIEW public.crm_customer_statement
WITH (security_invoker = true) AS
SELECT
  c.id AS customer_id,
  c.name AS customer_name,
  c.company AS customer_company,
  c.currency AS currency,
  count(d.id) FILTER (WHERE d.type = 'invoice' AND d.status NOT IN ('draft', 'void') AND d.deleted_at IS NULL) AS invoices_count,
  coalesce(sum(coalesce((d.data->>'total')::numeric, 0)) FILTER (WHERE d.type = 'invoice' AND d.status NOT IN ('draft', 'void') AND d.deleted_at IS NULL), 0)::numeric(14,2) AS total_invoiced,
  coalesce(sum(coalesce((d.data->>'paid')::numeric, 0)) FILTER (WHERE d.type = 'invoice' AND d.status NOT IN ('draft', 'void') AND d.deleted_at IS NULL), 0)::numeric(14,2) AS total_paid,
  coalesce(sum(greatest(0, coalesce((d.data->>'total')::numeric, 0) - coalesce((d.data->>'paid')::numeric, 0))) FILTER (WHERE d.type = 'invoice' AND d.status NOT IN ('draft', 'void') AND d.deleted_at IS NULL), 0)::numeric(14,2) AS total_due
FROM public.crm_customers c
LEFT JOIN public.crm_docs d ON d.customer_id = c.id
WHERE c.deleted_at IS NULL
GROUP BY c.id, c.name, c.company, c.currency;

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_publication_tables
    WHERE pubname = 'supabase_realtime' AND tablename = 'crm_payment_reminders'
  ) THEN
    ALTER PUBLICATION supabase_realtime ADD TABLE public.crm_payment_reminders;
  END IF;
END $$;
