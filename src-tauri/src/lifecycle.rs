//! Vigilancia de sesión y energía: las señales del sistema de que la persona
//! deja el equipo revocan la sesión. Qué señal revoca lo decide una función
//! sin sistema por plataforma ([`revoking_reason`], [`revoking_signal`]).
use crate::ipc::{Shared, reason};
use std::sync::Arc;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use tauri::Manager;

/// Monitor de energía y sesión de macOS y Windows, con lo que hace falta
/// recordar entre un aviso y el siguiente.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) struct PowerWatch {
    power: rightkit_power::Power,
    /// Las pantallas estaban apagadas la última vez que se miró.
    display_off: std::sync::atomic::AtomicBool,
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn start(app: &mut tauri::App, shared: Arc<Shared>) {
    let handle = app.handle().clone();
    let signal = shared.clone();
    // El monitor despierta a la aplicación con cada cambio; qué cambió se lee
    // después y decide si revoca. Hasta que el monitor queda registrado no
    // hay nada que leer: el vigilante de `setup` lo atiende en su vuelta.
    let power = rightkit_power::Power::spawn(move || {
        if let Some(watch) = handle.try_state::<PowerWatch>() {
            watch.attend(&handle, &signal);
        }
    });
    let handle = app.handle().clone();
    let signal = shared.clone();
    // La suspensión no espera al siguiente pase: revoca el propio aviso.
    power.on_suspending(move || signal.revoke(&handle, reason::SUSPEND));
    let ready = power.is_reading();
    shared.set_monitor_ready(ready);
    // Si no arranca, el vigilante de `setup` lo anota como `session.monitor_lost`.
    if ready {
        monitor_ready();
    }
    app.manage(PowerWatch {
        power,
        display_off: std::sync::atomic::AtomicBool::new(false),
    });
}

/// Por qué un aviso del monitor revoca la sesión, si la revoca.
///
/// Revocar cierra el almacén y descarta la importación y el borrador que la
/// persona tuviera a medias: por eso solo revoca lo que dice que deja el
/// equipo o que otra persona puede tenerlo delante. Volver (reanudar,
/// desbloquear, recuperar la sesión) no revoca nada, y enchufar el cargador
/// o el ahorro de energía ni siquiera son avisos de esta lista. La
/// suspensión la revoca su propio aviso inmediato (`on_suspending`), antes
/// de que el evento llegue aquí. Un aviso que esta versión no conoce revoca:
/// no se sabe qué dice de la persona.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn revoking_reason(event: &rightkit_power::Event) -> Option<&'static str> {
    use rightkit_power::Event;
    match event {
        Event::Locked => Some(reason::SESSION_LOCK),
        Event::SessionInactive => Some(reason::SESSION_INACTIVE),
        Event::EndingSession(_) => Some(reason::SESSION_END),
        Event::Suspending(_) | Event::Resumed | Event::Unlocked | Event::SessionActive => None,
        _ => Some(reason::POWER_MONITOR),
    }
}

/// Las pantallas acaban de apagarse: lo estaban encendidas y ya no.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn display_went_off(was_off: bool, is_off: bool) -> bool {
    is_off && !was_off
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl PowerWatch {
    /// El monitor está leyendo los avisos del sistema.
    pub(crate) fn is_reading(&self) -> bool {
        self.power.is_reading()
    }

    /// Atiende lo que el monitor tenga pendiente: revoca por lo que dice que
    /// la persona deja el equipo y contesta a los avisos que el sistema
    /// espera. Lo llaman el propio monitor, en cuanto algo cambia, y el
    /// vigilante cada segundo; cada aviso lo recibe uno solo de los dos.
    pub(crate) fn attend(&self, handle: &tauri::AppHandle, shared: &Shared) {
        use rightkit_power::Event;
        use std::sync::atomic::Ordering;
        for event in self.power.events() {
            if let Some(reason) = revoking_reason(&event) {
                shared.revoke(handle, reason);
            }
            // El sistema espera la respuesta a estos dos. La suspensión la
            // revocó su aviso inmediato y el cierre de sesión se acaba de
            // revocar: en los dos casos `revoke` aguardó, con su plazo, a
            // que una acción en curso soltara el controlador. Si el plazo
            // se agotó consta como `session.revoke_pending`.
            let acknowledged = match event {
                Event::Suspending(ack) => {
                    ack.done();
                    Some("suspending")
                }
                Event::EndingSession(ack) => {
                    ack.done();
                    Some("ending_session")
                }
                _ => None,
            };
            if let Some(kind) = acknowledged {
                tracing::debug!(target: crate::LOG_TARGET,
                    event_name = "session.power_event_acknowledged",
                    kind,
                    "Aviso del sistema atendido"
                );
            }
        }
        let is_off = self.power.conditions().display_off;
        let was_off = self.display_off.swap(is_off, Ordering::SeqCst);
        if display_went_off(was_off, is_off) {
            shared.revoke(handle, reason::DISPLAY_OFF);
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn start(app: &mut tauri::App, shared: Arc<Shared>) {
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let ready = || shared.set_monitor_ready(true);
        let revoke = |reason: &'static str| shared.revoke(&handle, reason);
        watch_session(&shared, logind::watch_linux(ready, &revoke), &revoke).await;
    });
}

/// Sigue la vigilancia de Linux hasta que se pierde. Perderla, o no llegar a
/// establecerla, apaga el testigo que el núcleo consulta antes de abrir un
/// almacén y revoca la sesión: sin vigilancia nadie avisaría del bloqueo.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
pub(crate) async fn watch_session(
    shared: &Shared,
    watching: impl Future<Output = Result<(), logind::MonitorStep>>,
    revoke: impl Fn(&'static str),
) {
    if watching.await.is_err() {
        shared.set_monitor_ready(false);
        revoke(reason::MONITOR_LOST);
    }
}

fn monitor_ready() {
    tracing::info!(
        event_name = "session.monitor_ready",
        "Vigilancia de sesión y energía activa"
    );
}

/// logind: la sesión propia, sus señales y el retraso de la suspensión.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
mod logind;

#[cfg(test)]
mod tests;
