//! Vigilancia de sesión y energía: las señales del sistema de que la persona
//! deja el equipo revocan la sesión. Qué señal revoca lo decide una función
//! sin sistema por plataforma ([`revoking_reason`], [`revoking_signal`]).
use crate::ipc::announce_lock;
use crate::session::{Shared, reason};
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
    // hay nada que leer: el vigilante (`watchdog`) lo atiende en su vuelta.
    let power = rightkit_power::Power::spawn(move || {
        if let Some(watch) = handle.try_state::<PowerWatch>() {
            watch.attend(&handle, &signal);
        }
    });
    let handle = app.handle().clone();
    let signal = shared.clone();
    // La suspensión no espera al siguiente pase: revoca el propio aviso.
    power.on_suspending(move || signal.revoke(reason::SUSPEND, || announce_lock(&handle)));
    let ready = power.is_reading();
    shared.set_monitor_ready(ready);
    // Si no arranca, el vigilante lo anota como `session.monitor_lost`.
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

    /// Atiende lo que el monitor tenga pendiente ([`attend_events`]). Lo
    /// llaman el propio monitor, en cuanto algo cambia, y el vigilante cada
    /// segundo; cada aviso lo recibe uno solo de los dos.
    pub(crate) fn attend(&self, handle: &tauri::AppHandle, shared: &Shared) {
        use std::sync::atomic::Ordering;
        let is_off = self.power.conditions().display_off;
        let was_off = self.display_off.swap(is_off, Ordering::SeqCst);
        let display = Display { was_off, is_off };
        attend_events(self.power.events(), display, |reason| {
            shared.revoke(reason, || announce_lock(handle));
        });
    }
}

/// Las pantallas, la última vez que se miró y ahora.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[derive(Clone, Copy)]
pub(crate) struct Display {
    /// Estaban apagadas la última vez.
    pub(crate) was_off: bool,
    /// Están apagadas ahora.
    pub(crate) is_off: bool,
}

/// Atiende los avisos del monitor en su orden: revoca por lo que dice que la
/// persona deja el equipo ([`revoking_reason`]) y contesta a los avisos que
/// el sistema espera. Después revoca si las pantallas acaban de apagarse.
///
/// El sistema aguarda la respuesta a la suspensión y al cierre de sesión, y
/// la respuesta sale siempre después de revocar: la suspensión la revocó su
/// aviso inmediato (`on_suspending`) y el cierre de sesión se revoca aquí,
/// antes de contestar. En los dos casos `revoke` aguardó, con su plazo, a
/// que una acción en curso soltara el controlador; si el plazo se agotó
/// consta como `session.revoke_pending`.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn attend_events(
    events: impl IntoIterator<Item = rightkit_power::Event>,
    display: Display,
    mut revoke: impl FnMut(&'static str),
) {
    use rightkit_power::Event;
    for event in events {
        if let Some(reason) = revoking_reason(&event) {
            revoke(reason);
        }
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
    if display_went_off(display.was_off, display.is_off) {
        revoke(reason::DISPLAY_OFF);
    }
}

/// La vigilancia de Linux corre en un hilo propio, no en una tarea del
/// entorno asíncrono: antes de suspender, `revoke` aguarda hasta su plazo a
/// que una acción en curso suelte el controlador, y esa espera ocupa el hilo
/// que la hace. En el suyo no retiene a nadie más, y el retraso de la
/// suspensión no se suelta hasta que `revoke` vuelve.
#[cfg(target_os = "linux")]
pub(crate) fn start(app: &mut tauri::App, shared: Arc<Shared>) {
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        let ready = || shared.set_monitor_ready(true);
        let revoke = |reason: &'static str| shared.revoke(reason, || announce_lock(&handle));
        let watching = watch_session(&shared, logind::watch_linux(ready, &revoke), &revoke);
        tauri::async_runtime::block_on(watching);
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
