//! Cuándo sincronizar sin que nadie pulse nada: al abrir, poco después de cada cambio, al volver a la
//! ventana y cada pocos minutos para traer lo del teléfono. Aquí solo se decide; la app pone el reloj
//! y hace la llamada. Los tiempos van en milisegundos.

use crate::db::LocalDb;
use crate::sync::SyncOutcome;
use crate::Result;

/// Encendida salvo que se apague en Mi negocio › Conexiones (`"0"`).
pub const ENABLED_META: &str = "sync:auto";
/// Ya se sincronizó alguna vez desde este equipo. Hasta entonces no se sube nada solo: lo que haya
/// guardado de antes (pruebas incluidas) sale la primera vez que se pulsa «Sincronizar».
pub const READY_META: &str = "sync:auto_ready";

/// Lo que se espera sin cambios nuevos antes de subir: así no sube a cada letra.
const QUIET: i64 = 4_000;
/// Escribiendo sin parar, como mucho esto.
const MAX_WAIT: i64 = 30_000;
/// Cada cuánto se mira si hay algo nuevo en el servidor.
const EVERY: i64 = 45_000;
/// Al volver a la ventana se mira si pasó al menos esto.
const ON_FOCUS: i64 = 10_000;
/// Lo que se espera tras un fallo, cada vez más.
const RETRY: [i64; 4] = [15_000, 60_000, 5 * 60_000, 15 * 60_000];

/// Cuántos cambios hay por intentar y cuándo fue el último (`LocalDb::fresh_outbox`).
pub type Mark = (u64, String);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Health {
    /// Aún no se ha intentado desde que se abrió la app.
    #[default]
    Unknown,
    Ok,
    Offline,
    SignedOut,
    Failed(String),
}

#[derive(Debug, Clone, Default)]
pub struct AutoSync {
    pub health: Health,
    /// La última vez que salió bien.
    pub last_ok: Option<i64>,
    last_try: Option<i64>,
    fails: usize,
    focus: bool,
    mark: Mark,
    /// Cuándo cambió la marca por última vez y cuándo empezó esta tanda de cambios.
    changed: i64,
    first: i64,
    /// Lo que quedó sin subir aunque la vuelta salió bien: no se insiste hasta que cambie.
    stuck: Option<Mark>,
}

impl AutoSync {
    /// Se volvió a la ventana.
    pub fn focused(&mut self) {
        self.focus = true;
    }

    /// Se entró con una cuenta: lo de antes ya no cuenta.
    pub fn signed_in(&mut self) {
        *self = Self::default();
    }

    /// Si toca sincronizar ahora.
    pub fn due(&mut self, now: i64, mark: Mark) -> bool {
        self.due_with_interval(now, mark, None)
    }

    /// Como `due`, pero permite un intervalo más corto cuando se está viendo un documento compartido.
    pub fn due_with_interval(&mut self, now: i64, mark: Mark, fast_ms: Option<i64>) -> bool {
        if mark != self.mark {
            if self.mark.0 == 0 || self.stuck.as_ref() == Some(&self.mark) {
                self.first = now;
            }
            self.changed = now;
            self.mark = mark;
        }
        if self.health == Health::SignedOut {
            return false;
        }
        let Some(last) = self.last_try else { return true };
        if self.fails > 0 {
            return now - last >= RETRY[(self.fails - 1).min(RETRY.len() - 1)];
        }
        let pending = self.mark.0 > 0 && self.stuck.as_ref() != Some(&self.mark);
        if pending && (now - self.changed >= QUIET || now - self.first >= MAX_WAIT) {
            return true;
        }
        if std::mem::take(&mut self.focus) && now - last >= ON_FOCUS {
            return true;
        }
        let interval = fast_ms.map(|v| v.min(EVERY)).unwrap_or(EVERY);
        now - last >= interval
    }

    /// Empieza un intento (también uno a mano).
    pub fn started(&mut self, now: i64) {
        self.last_try = Some(now);
    }

    /// Cómo salió, con la marca que había al empezar y la que queda.
    pub fn finished(&mut self, now: i64, outcome: &SyncOutcome, before: &Mark, after: &Mark) {
        self.last_try = Some(now);
        self.fails = match outcome {
            SyncOutcome::Done(_) => 0,
            _ => self.fails + 1,
        };
        self.stuck = None;
        self.health = match outcome {
            SyncOutcome::Done(_) => {
                self.last_ok = Some(now);
                self.stuck = (after.0 > 0 && after == before).then(|| after.clone());
                Health::Ok
            }
            SyncOutcome::Offline => Health::Offline,
            SyncOutcome::SignedOut => Health::SignedOut,
            SyncOutcome::Failed(e) => Health::Failed(e.clone()),
        };
    }

    /// Los segundos que faltan para el siguiente intento tras un fallo.
    pub fn retry_in(&self, now: i64) -> Option<i64> {
        let last = self.last_try.filter(|_| self.fails > 0 && self.health != Health::SignedOut)?;
        Some(((last + RETRY[(self.fails - 1).min(RETRY.len() - 1)] - now) / 1000).max(0))
    }
}

impl LocalDb {
    pub fn auto_sync_on(&self) -> bool {
        self.get_meta(ENABLED_META).ok().flatten().as_deref() != Some("0")
    }

    pub fn set_auto_sync(&self, on: bool) -> Result<()> {
        self.set_meta(ENABLED_META, if on { "1" } else { "0" })
    }

    /// Ya se sincronizó alguna vez desde aquí.
    pub fn auto_sync_ready(&self) -> bool {
        self.get_meta(READY_META).ok().flatten().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::SyncReport;

    const S: i64 = 1000;
    fn mark(n: u64, at: &str) -> Mark {
        (n, at.to_string())
    }
    fn ok() -> SyncOutcome {
        SyncOutcome::Done(SyncReport::default())
    }
    /// Una que ya sincronizó al abrir, en el segundo cero.
    fn opened() -> AutoSync {
        let mut a = AutoSync::default();
        assert!(a.due(0, mark(0, "")), "al abrir, enseguida");
        a.started(0);
        a.finished(0, &ok(), &mark(0, ""), &mark(0, ""));
        a
    }

    #[test]
    fn a_change_goes_up_when_typing_stops() {
        let mut a = opened();
        assert!(!a.due(10 * S, mark(1, "a")));
        assert!(!a.due(12 * S, mark(1, "b")), "sigue escribiendo");
        assert!(!a.due(15 * S, mark(1, "b")));
        assert!(a.due(16 * S, mark(1, "b")), "cuatro segundos en calma");
        a.finished(17 * S, &ok(), &mark(1, "b"), &mark(0, ""));
        assert!(!a.due(30 * S, mark(0, "")));
        // Escribiendo sin parar también sube, cada medio minuto (`MAX_WAIT = 30 s`).
        a.finished(39 * S, &ok(), &mark(0, ""), &mark(0, ""));
        let first = (40..100).find(|t| a.due(t * S, mark(1, &format!("t{t:03}"))));
        assert_eq!(first, Some(70));
    }

    #[test]
    fn it_looks_for_news_every_few_minutes_and_on_focus() {
        let mut a = opened();
        assert!(!a.due(44 * S, mark(0, "")));
        assert!(a.due(45 * S, mark(0, "")));
        a.finished(45 * S, &ok(), &mark(0, ""), &mark(0, ""));
        a.focused();
        assert!(!a.due(50 * S, mark(0, "")), "acaba de mirar");
        assert!(!a.due(60 * S, mark(0, "")), "ese aviso ya pasó");
        a.focused();
        assert!(a.due(61 * S, mark(0, "")));
        // Con documento compartido abierto se comprueba cada 15 s.
        a.finished(100 * S, &ok(), &mark(0, ""), &mark(0, ""));
        assert!(!a.due_with_interval(114 * S, mark(0, ""), Some(15 * S)));
        assert!(a.due_with_interval(115 * S, mark(0, ""), Some(15 * S)));
    }

    #[test]
    fn failures_wait_longer_each_time_and_a_lost_session_stops() {
        let mut a = opened();
        let m = mark(1, "a");
        a.due(10 * S, m.clone());
        for (at, wait) in [(20, 15), (100, 60), (300, 300), (1000, 900), (3000, 900)] {
            a.finished(at * S, &SyncOutcome::Offline, &m, &m);
            assert_eq!(a.retry_in(at * S), Some(wait));
            assert!(!a.due((at + wait - 1) * S, m.clone()));
            assert!(a.due((at + wait) * S, m.clone()));
        }
        assert_eq!(a.health, Health::Offline);
        a.finished(5000 * S, &SyncOutcome::SignedOut, &m, &m);
        assert!(!a.due(99_999 * S, mark(2, "b")) && a.retry_in(5000 * S).is_none());
        a.signed_in();
        assert!(a.due(100_000 * S, mark(2, "b")));
    }

    #[test]
    fn what_cannot_go_up_does_not_loop() {
        let mut a = opened();
        let m = mark(2, "a");
        a.due(10 * S, m.clone());
        assert!(a.due(14 * S, m.clone()));
        a.finished(15 * S, &ok(), &m, &m);
        assert!(!a.due(35 * S, m.clone()), "salió bien y sigue ahí: no se insiste");
        assert!(!a.due(36 * S, mark(3, "b")));
        assert!(a.due(40 * S, mark(3, "b")), "un cambio nuevo sí");
        let db = LocalDb::open_in_memory().unwrap();
        assert!(db.auto_sync_on() && !db.auto_sync_ready());
        db.set_auto_sync(false).unwrap();
        assert!(!db.auto_sync_on());
    }
}
