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
            // El sistema espera la respuesta a estos dos, ya con la sesión
            // revocada.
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
        if watch_linux(ready, revoke).await.is_err() {
            shared.set_monitor_ready(false);
            shared.revoke(&handle, reason::MONITOR_LOST);
        }
    });
}

fn monitor_ready() {
    tracing::info!(
        event_name = "session.monitor_ready",
        "Vigilancia de sesión y energía activa"
    );
}

/// Paso en el que falló la vigilancia de la sesión.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MonitorStep {
    /// Conectar con el bus del sistema.
    Connect,
    /// Encontrar la sesión propia.
    Session,
    /// Suscribirse a sus señales.
    Subscribe,
    /// El bus dejó de enviar señales.
    StreamEnded,
}
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
impl MonitorStep {
    /// Palabra fija para el diagnóstico.
    fn name(self) -> &'static str {
        match self {
            Self::Connect => "connect",
            Self::Session => "session",
            Self::Subscribe => "subscribe",
            Self::StreamEnded => "stream_ended",
        }
    }
}

/// Anota en qué paso falló la vigilancia, sin el texto del error del bus:
/// puede contener rutas del bus e identificadores de usuario.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
fn monitor_failed(step: MonitorStep) -> MonitorStep {
    tracing::warn!(
        event_name = "session.monitor_failed",
        step = step.name(),
        "Falló la vigilancia de sesión"
    );
    step
}

/// Lo que logind dice de la sesión propia.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionSignal {
    /// El equipo va a suspenderse o acaba de volver.
    Sleep,
    /// Alguien pidió a logind bloquear la sesión (`loginctl lock-session`).
    Lock,
    /// La sesión es, o deja de ser, la activa.
    Active(bool),
    /// El escritorio dice que la pantalla está, o deja de estar, bloqueada.
    /// GNOME y KDE bloquean por su cuenta y lo anotan aquí: no pasan por
    /// la señal `Lock`.
    LockedHint(bool),
}

/// Por qué una señal de logind revoca la sesión, si la revoca: la persona
/// deja el equipo. Desbloquear o volver a ser la sesión activa no revoca.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
pub(crate) fn revoking_signal(signal: SessionSignal) -> Option<&'static str> {
    match signal {
        SessionSignal::Sleep => Some(reason::SUSPEND),
        SessionSignal::Lock | SessionSignal::LockedHint(true) => Some(reason::SESSION_LOCK),
        SessionSignal::Active(false) => Some(reason::SESSION_INACTIVE),
        SessionSignal::Active(true) | SessionSignal::LockedHint(false) => None,
    }
}

/// Conecta con logind en el bus del sistema y encuentra la sesión propia:
/// devuelve el gestor y la sesión.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
async fn logind_session() -> Result<(zbus::Proxy<'static>, zbus::Proxy<'static>), MonitorStep> {
    let connection = zbus::Connection::system()
        .await
        .map_err(|_| monitor_failed(MonitorStep::Connect))?;
    let manager = zbus::Proxy::new(
        &connection,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .await
    .map_err(|_| monitor_failed(MonitorStep::Connect))?;
    let path: zbus::OwnedObjectPath = manager
        .call("GetSessionByPID", &(std::process::id(),))
        .await
        .map_err(|_| monitor_failed(MonitorStep::Session))?;
    let session = zbus::Proxy::new(
        &connection,
        "org.freedesktop.login1",
        path,
        "org.freedesktop.login1.Session",
    )
    .await
    .map_err(|_| monitor_failed(MonitorStep::Session))?;
    Ok((manager, session))
}

/// Sigue las señales de logind de la sesión propia. Llama a `ready` cuando
/// la vigilancia queda establecida y a `revoke` con el motivo de cada señal
/// que revoca ([`revoking_signal`]). Solo vuelve con el paso que falló: que
/// cualquiera de las fuentes deje de enviar es perder la vigilancia. También
/// se compila en las pruebas de macOS, que comprueban el fallo de conexión
/// sin un bus del sistema.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
async fn watch_linux(ready: impl Fn(), revoke: impl Fn(&'static str)) -> Result<(), MonitorStep> {
    use futures_util::{
        StreamExt,
        future::ready as now,
        stream::{once, select},
    };
    let (manager, session) = logind_session().await?;
    let sleep = manager
        .receive_signal("PrepareForSleep")
        .await
        .map_err(|_| monitor_failed(MonitorStep::Subscribe))?;
    let lock = session
        .receive_signal("Lock")
        .await
        .map_err(|_| monitor_failed(MonitorStep::Subscribe))?;
    let active = session.receive_property_changed::<bool>("Active").await;
    let locked = session.receive_property_changed::<bool>("LockedHint").await;
    // Cada fuente, como señales de la sesión y con su final marcado: si una
    // se agota, las demás no lo tapan.
    let ended = || once(now(Err(MonitorStep::StreamEnded)));
    let sleep = sleep.map(|_| Ok(SessionSignal::Sleep)).chain(ended());
    let lock = lock.map(|_| Ok(SessionSignal::Lock)).chain(ended());
    let active = active
        .then(|change| async move {
            let value = change.get().await.map_err(|_| MonitorStep::Session)?;
            Ok(SessionSignal::Active(value))
        })
        .chain(ended());
    let locked = locked
        .then(|change| async move {
            let value = change.get().await.map_err(|_| MonitorStep::Session)?;
            Ok(SessionSignal::LockedHint(value))
        })
        .chain(ended());
    let mut signals = Box::pin(select(select(sleep, lock), select(active, locked)));
    ready();
    monitor_ready();
    loop {
        match signals.next().await {
            Some(Ok(signal)) => {
                if let Some(reason) = revoking_signal(signal) {
                    revoke(reason);
                }
            }
            Some(Err(step)) => return Err(monitor_failed(step)),
            None => return Err(monitor_failed(MonitorStep::StreamEnded)),
        }
    }
}

#[cfg(test)]
mod tests;
