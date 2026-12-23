//! Vigilancia de sesión y energía: cualquier señal del sistema de que la
//! persona deja el equipo revoca la sesión.
use crate::ipc::{Shared, reason};
use std::sync::Arc;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use tauri::Manager;

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn start(app: &mut tauri::App, shared: Arc<Shared>) {
    let handle = app.handle().clone();
    let signal = shared.clone();
    // El monitor no distingue aquí el tipo de cambio de sesión o energía:
    // todos revocan. Un bloqueo de más solo obliga a escribir la frase otra
    // vez; uno de menos dejaría el almacén abierto sin la persona delante.
    let power = rightkit_power::Power::spawn(move || signal.revoke(&handle, reason::POWER_MONITOR));
    let handle = app.handle().clone();
    let signal = shared.clone();
    power.on_suspending(move || signal.revoke(&handle, reason::SUSPEND));
    let ready = power.is_reading();
    shared.set_monitor_ready(ready);
    // Si no arranca, el vigilante de `setup` lo anota como `session.monitor_lost`.
    if ready {
        monitor_ready();
    }
    app.manage(power);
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

/// Anota en qué paso falló la vigilancia, sin el texto del error del bus:
/// puede contener rutas del bus e identificadores de usuario.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
fn monitor_failed(step: &'static str) -> &'static str {
    tracing::warn!(
        event_name = "session.monitor_failed",
        step,
        "Falló la vigilancia de sesión"
    );
    step
}

/// Sigue las señales de logind de la sesión propia. Llama a `ready` cuando
/// la vigilancia queda establecida y a `revoke` con el motivo de cada señal.
/// Solo vuelve con el paso que falló. También se compila en las pruebas de
/// macOS, que comprueban el fallo de conexión sin un bus del sistema.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
async fn watch_linux(ready: impl Fn(), revoke: impl Fn(&'static str)) -> Result<(), &'static str> {
    use futures_util::{
        StreamExt,
        future::{Either, select},
    };
    let connection = zbus::Connection::system()
        .await
        .map_err(|_| monitor_failed("connect"))?;
    let manager = zbus::Proxy::new(
        &connection,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .await
    .map_err(|_| monitor_failed("connect"))?;
    let path: zbus::OwnedObjectPath = manager
        .call("GetSessionByPID", &(std::process::id(),))
        .await
        .map_err(|_| monitor_failed("session"))?;
    let session = zbus::Proxy::new(
        &connection,
        "org.freedesktop.login1",
        path,
        "org.freedesktop.login1.Session",
    )
    .await
    .map_err(|_| monitor_failed("session"))?;
    let mut sleep = manager
        .receive_signal("PrepareForSleep")
        .await
        .map_err(|_| monitor_failed("subscribe"))?;
    let mut lock = session
        .receive_signal("Lock")
        .await
        .map_err(|_| monitor_failed("subscribe"))?;
    let mut active = session.receive_property_changed::<bool>("Active").await;
    ready();
    monitor_ready();
    loop {
        let sleep_or_lock = Box::pin(select(sleep.next(), lock.next()));
        match select(sleep_or_lock, active.next()).await {
            Either::Left((Either::Left((Some(_), _)), _)) => revoke(reason::SUSPEND),
            Either::Left((Either::Right((Some(_), _)), _)) => revoke(reason::SESSION_LOCK),
            Either::Right((Some(change), _)) => {
                if !change.get().await.map_err(|_| monitor_failed("session"))? {
                    revoke(reason::SESSION_INACTIVE);
                }
            }
            _ => return Err(monitor_failed("stream_ended")),
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests;
