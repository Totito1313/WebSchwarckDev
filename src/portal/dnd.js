// Modo «No molestar / Turno» compartido entre el portal web (/cliente-nuevo/), la app
// móvil y la Edge Function de Supabase (portal/index.ts).
//
// · Clientes: se guarda en portal_members.prefs.dnd (sincronizado con su cuenta).
// · Estudio: se guarda en auth.user.user_metadata.dnd + espejo local en localStorage.

export const DND_STORAGE_KEY = 'portal:dnd:v1';

export const DEFAULT_DND = {
  enabled: false,
  pausedUntil: null,
  start: '20:00',
  end: '09:00',
  weekends: false,
  allowUrgent: true,
  tz: 'America/Caracas',
};

export const DND_PRESETS = [
  {
    id: 'turno',
    label: 'Turno laboral',
    sub: 'Silencio 19:00–09:00 y fines de semana',
    patch: { enabled: true, start: '19:00', end: '09:00', weekends: true },
  },
  {
    id: 'noche',
    label: 'Noche tranquila',
    sub: 'Silencio 21:00–08:00 todos los días',
    patch: { enabled: true, start: '21:00', end: '08:00', weekends: false },
  },
  {
    id: 'extendido',
    label: 'Descanso nocturno',
    sub: 'Silencio 22:00–07:30 todos los días',
    patch: { enabled: true, start: '22:00', end: '07:30', weekends: false },
  },
];

function validHm(v, fallback) {
  const m = /^(\d{1,2}):(\d{2})$/.exec(String(v ?? '').trim());
  if (!m) return fallback;
  const h = Number(m[1]);
  const min = Number(m[2]);
  if (h < 0 || h > 23 || min < 0 || min > 59) return fallback;
  return `${String(h).padStart(2, '0')}:${String(min).padStart(2, '0')}`;
}

export function normalizeDnd(raw) {
  const src = raw && typeof raw === 'object' ? raw : {};
  const tz =
    typeof src.tz === 'string' && src.tz.trim()
      ? src.tz.trim()
      : (() => {
          try {
            return Intl.DateTimeFormat().resolvedOptions().timeZone || 'America/Caracas';
          } catch {
            return 'America/Caracas';
          }
        })();
  return {
    enabled: Boolean(src.enabled),
    pausedUntil:
      typeof src.pausedUntil === 'string' && Number.isFinite(Date.parse(src.pausedUntil))
        ? src.pausedUntil
        : null,
    start: validHm(src.start, DEFAULT_DND.start),
    end: validHm(src.end, DEFAULT_DND.end),
    weekends: Boolean(src.weekends),
    allowUrgent: src.allowUrgent !== false,
    tz,
  };
}

function hmToMinutes(hm) {
  const [h, m] = hm.split(':').map(Number);
  return h * 60 + m;
}

export function getDndStatus(raw, now = new Date()) {
  const dnd = normalizeDnd(raw);
  if (dnd.pausedUntil) {
    const until = Date.parse(dnd.pausedUntil);
    if (Number.isFinite(until) && until > now.getTime()) {
      const label = new Date(until).toLocaleTimeString('es', {
        hour: '2-digit',
        minute: '2-digit',
        hour12: false,
      });
      const sameDay = new Date(until).toDateString() === now.toDateString();
      const untilLabel = sameDay ? `las ${label}` : `mañana ${label}`;
      return {
        active: true,
        reason: 'paused',
        untilLabel,
        summary: `En pausa hasta ${untilLabel}`,
      };
    }
  }

  if (!dnd.enabled) {
    return {
      active: false,
      reason: null,
      untilLabel: null,
      summary: 'Avisos activos',
    };
  }

  let weekday = '';
  let minutes = 0;
  try {
    const parts = new Intl.DateTimeFormat('en-US', {
      timeZone: dnd.tz,
      weekday: 'short',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    }).formatToParts(now);
    const get = (t) => parts.find((p) => p.type === t)?.value || '';
    weekday = get('weekday').toLowerCase();
    minutes = (Number(get('hour')) % 24) * 60 + Number(get('minute'));
  } catch {
    minutes = now.getHours() * 60 + now.getMinutes();
    weekday = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'][now.getDay()];
  }

  if (dnd.weekends && (weekday.startsWith('sat') || weekday.startsWith('sun'))) {
    return {
      active: true,
      reason: 'weekend',
      untilLabel: `el lunes ${dnd.end}`,
      summary: `Fin de semana en silencio · vuelve el lunes ${dnd.end}`,
    };
  }

  const startMin = hmToMinutes(dnd.start);
  const endMin = hmToMinutes(dnd.end);
  const inWindow =
    startMin !== endMin &&
    (startMin > endMin ? minutes >= startMin || minutes < endMin : minutes >= startMin && minutes < endMin);

  if (inWindow) {
    return {
      active: true,
      reason: 'schedule',
      untilLabel: `las ${dnd.end}`,
      summary: `Horario silencioso hasta las ${dnd.end}`,
    };
  }

  return {
    active: false,
    reason: null,
    untilLabel: null,
    summary: `Turno activo · silencio ${dnd.start}–${dnd.end}`,
  };
}

/** Calcula una fecha ISO futura para pausas rápidas: `1h`, `2h`, `tomorrow`. */
export function pauseUntilIso(kind, endHm = '09:00', now = new Date()) {
  if (kind === '1h') return new Date(now.getTime() + 3_600_000).toISOString();
  if (kind === '2h') return new Date(now.getTime() + 7_200_000).toISOString();
  if (kind === 'tomorrow') {
    const [h, m] = validHm(endHm, '09:00').split(':').map(Number);
    const target = new Date(now);
    target.setDate(target.getDate() + 1);
    target.setHours(h, m, 0, 0);
    return target.toISOString();
  }
  return null;
}

export function readLocalDnd() {
  try {
    const raw = localStorage.getItem(DND_STORAGE_KEY);
    return raw ? normalizeDnd(JSON.parse(raw)) : normalizeDnd(null);
  } catch {
    return normalizeDnd(null);
  }
}

export function writeLocalDnd(dnd) {
  try {
    localStorage.setItem(DND_STORAGE_KEY, JSON.stringify(normalizeDnd(dnd)));
  } catch {
    // almacenamiento privado o lleno
  }
}

/** Lee la configuración de DND activa para quien está conectado en el portal web. */
export function currentPortalDnd(app) {
  if (app?.studio) {
    const meta = app.user?.user_metadata?.dnd;
    return meta ? normalizeDnd(meta) : readLocalDnd();
  }
  const prefsDnd = app?.member?.prefs?.dnd;
  return prefsDnd ? normalizeDnd(prefsDnd) : readLocalDnd();
}
