//! Revocación de la sesión: por qué se revoca, qué ocurre con el candado
//! del controlador y qué queda anotado.
use crate::LOG_TARGET;
use std::{
    sync::{Mutex, TryLockError},
    time::Duration,
};

/// Motivos por los que se revoca la sesión. Son identificadores fijos: lo único
/// que llega al registro sobre la causa de un bloqueo.
pub(crate) mod reason {
    pub(crate) const WINDOW_CLOSED: &str = "window_closed";
    pub(crate) const SUSPEND: &str = "suspend";
    /// La sesión o la pantalla se bloquearon.
    pub(crate) const SESSION_LOCK: &str = "session_lock";
    /// La sesión dejó de ser la activa: otra persona puede usar el equipo.
    pub(crate) const SESSION_INACTIVE: &str = "session_inactive";
    pub(crate) const MONITOR_LOST: &str = "monitor_lost";
    /// La persona cierra la sesión o apaga el equipo (macOS y Windows).
    pub(crate) const SESSION_END: &str = "session_end";
    /// Todas las pantallas se apagaron (macOS y Windows).
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    pub(crate) const DISPLAY_OFF: &str = "display_off";
    /// Aviso del monitor de energía que esta versión no conoce: se revoca,
    /// porque no se sabe qué dice de la persona (macOS y Windows).
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    pub(crate) const POWER_MONITOR: &str = "power_monitor";

    /// El sistema espera a la aplicación antes de seguir con lo que motiva
    /// la revocación: va a suspender o a cerrar la sesión. Solo entonces
    /// merece la pena aguardar a que termine una acción en curso.
    pub(crate) fn system_waits(reason: &str) -> bool {
        matches!(reason, SUSPEND | SESSION_END)
    }
}

/// Cuánto se aguarda a que una acción en curso suelte el controlador cuando
/// el sistema espera a la aplicación para suspender o cerrar la sesión.
/// Ninguna acción espera a una persona con el candado tomado: lo más largo
/// es derivar la clave al abrir un almacén. Queda por debajo de los cinco
/// segundos que logind concede por omisión a un retraso de suspensión.
pub(super) const SLEEP_PATIENCE: Duration = Duration::from_secs(3);
/// Cada cuánto se mira si el controlador quedó libre durante esa espera.
pub(super) const SLEEP_POLL: Duration = Duration::from_millis(20);

/// Qué ocurrió con el candado del controlador al revocar la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RevokeLock {
    /// El almacén quedó cerrado en el acto.
    Locked,
    /// Un fallo anterior envenenó el candado; el almacén se cerró igualmente.
    Recovered,
    /// Hay una acción a medias con el controlador tomado: cerrará el almacén
    /// al terminar, cuando vea la marca `revoked`. Ninguna espera a una
    /// persona en ese estado.
    Busy,
}

/// Cierra lo que protege `mutex` sin esperar. Un candado envenenado no impide
/// el cierre: si se omitiera, el almacén abierto seguiría en memoria.
pub(super) fn lock_on_revoke<T>(mutex: &Mutex<T>, lock: impl FnOnce(&mut T)) -> RevokeLock {
    match mutex.try_lock() {
        Ok(mut guard) => {
            lock(&mut guard);
            RevokeLock::Locked
        }
        Err(TryLockError::Poisoned(poisoned)) => {
            lock(&mut poisoned.into_inner());
            RevokeLock::Recovered
        }
        Err(TryLockError::WouldBlock) => RevokeLock::Busy,
    }
}

pub(super) fn log_revoke(reason: &'static str, outcome: RevokeLock) {
    tracing::info!(target: LOG_TARGET, event_name = "session.revoked", reason, "Sesión revocada");
    match outcome {
        RevokeLock::Locked => {}
        RevokeLock::Recovered => {
            tracing::error!(target: LOG_TARGET, event_name = "session.revoke_after_poison",
                reason,
                "Almacén cerrado tras un fallo anterior del controlador"
            );
        }
        RevokeLock::Busy => {
            tracing::warn!(target: LOG_TARGET, event_name = "session.revoke_pending",
                reason,
                "Hay una acción en curso: el almacén se cerrará cuando termine"
            );
        }
    }
}
