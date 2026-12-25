//! Revocación de la sesión: por qué se revoca, qué ocurre con el candado
//! del controlador y qué queda anotado.
use crate::LOG_TARGET;
use std::{
    sync::{Mutex, MutexGuard, TryLockError},
    time::Duration,
};

/// Motivos por los que se revoca la sesión. Son identificadores fijos: lo único
/// que llega al registro sobre la causa de un bloqueo.
pub(crate) mod reason {
    use std::time::Duration;

    pub(crate) const WINDOW_CLOSED: &str = "window_closed";
    pub(crate) const SUSPEND: &str = "suspend";
    /// La sesión o la pantalla se bloquearon.
    pub(crate) const SESSION_LOCK: &str = "session_lock";
    /// La sesión dejó de ser la activa: otra persona puede usar el equipo.
    pub(crate) const SESSION_INACTIVE: &str = "session_inactive";
    pub(crate) const MONITOR_LOST: &str = "monitor_lost";
    /// La persona cierra la sesión o apaga el equipo (aviso de Windows).
    pub(crate) const SESSION_END: &str = "session_end";
    /// Todas las pantallas se apagaron (macOS y Windows).
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    pub(crate) const DISPLAY_OFF: &str = "display_off";
    /// Aviso del monitor de energía que esta versión no conoce: se revoca,
    /// porque no se sabe qué dice de la persona (macOS y Windows).
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    pub(crate) const POWER_MONITOR: &str = "power_monitor";

    /// Sistema cuyos plazos rigen la espera de una revocación.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Host {
        /// Windows: el aviso de suspensión dispone de unos dos segundos, de
        /// los que el monitor reserva segundo y medio a la respuesta, y el
        /// cierre de sesión se retiene tres.
        Windows,
        /// Linux y macOS. logind concede por omisión cinco segundos a un
        /// retraso de suspensión; macOS no espera a nadie, y aguardar ahí
        /// solo aprovecha lo que el equipo tarde en dormirse.
        Other,
    }

    /// El sistema para el que se compiló la aplicación.
    pub(crate) const HOST: Host = if cfg!(target_os = "windows") {
        Host::Windows
    } else {
        Host::Other
    };

    /// Espera fuera de Windows: por debajo de los cinco segundos de logind.
    const PATIENCE: Duration = Duration::from_secs(3);
    /// Espera en Windows antes de suspender: lo que queda del aviso deja
    /// contestarlo a tiempo.
    const WINDOWS_SUSPEND_PATIENCE: Duration = Duration::from_secs(1);
    /// Espera en Windows antes de cerrar la sesión: la respuesta sale un
    /// segundo antes de que el sistema deje de retenerla.
    const WINDOWS_SESSION_END_PATIENCE: Duration = Duration::from_secs(2);

    /// Cuánto se aguarda a que una acción en curso suelte el controlador,
    /// si el motivo merece aguardar: solo cuando el sistema espera a la
    /// aplicación antes de seguir, porque va a suspender o a cerrar la
    /// sesión. Ninguna acción espera a una persona con el candado tomado:
    /// lo más largo es derivar la clave al abrir un almacén. El plazo queda
    /// siempre por debajo del que `host` concede; agotarlo consta como
    /// `session.revoke_pending`.
    pub(crate) fn patience(reason: &str, host: Host) -> Option<Duration> {
        match (reason, host) {
            (SUSPEND, Host::Windows) => Some(WINDOWS_SUSPEND_PATIENCE),
            (SESSION_END, Host::Windows) => Some(WINDOWS_SESSION_END_PATIENCE),
            (SUSPEND | SESSION_END, Host::Other) => Some(PATIENCE),
            _ => None,
        }
    }
}

/// Cada cuánto se mira si el controlador quedó libre durante la espera de
/// una revocación.
pub(super) const SLEEP_POLL: Duration = Duration::from_millis(20);

/// Qué ocurrió con el candado del controlador al revocar la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RevokeLock {
    /// El almacén quedó cerrado en el acto.
    Locked,
    /// Un fallo anterior envenenó el candado; el almacén se cerró igualmente.
    Recovered,
    /// Hay una acción a medias con el controlador tomado. No puede soltarlo
    /// sin ver esta revocación, así que cierra el almacén antes de hacerlo:
    /// termine, vaya a preguntar o falle (`session::hold`, que dice también
    /// la única salvedad). Ninguna espera a una persona en ese estado.
    Busy,
}

/// Toma `mutex` sin esperar y se lo entrega a `lock`, que cierra lo que
/// protege y lo suelta. Un candado envenenado no impide el cierre: si se
/// omitiera, el almacén abierto seguiría en memoria.
pub(super) fn lock_on_revoke<'mutex, T>(
    mutex: &'mutex Mutex<T>,
    lock: impl FnOnce(MutexGuard<'mutex, T>),
) -> RevokeLock {
    match mutex.try_lock() {
        Ok(guard) => {
            lock(guard);
            RevokeLock::Locked
        }
        Err(TryLockError::Poisoned(poisoned)) => {
            lock(poisoned.into_inner());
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
