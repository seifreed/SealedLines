use crate::Shared;
#[cfg(all(test, target_os = "macos"))]
#[test]
fn native_power_monitor_starts() {
    let power = rightkit_power::Power::spawn(|| {});
    assert!(power.is_reading());
}
use std::sync::{Arc, atomic::Ordering};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use tauri::Manager;

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn start(app: &mut tauri::App, shared: Arc<Shared>) {
    let handle = app.handle().clone();
    let signal = shared.clone();
    // shortcut: cualquier cambio de sesión o energía bloquea, filtrar si el uso exige menos interrupciones.
    let power = rightkit_power::Power::spawn(move || signal.revoke(&handle));
    let handle = app.handle().clone();
    let signal = shared.clone();
    power.on_suspending(move || signal.revoke(&handle));
    shared
        .monitor_ready
        .store(power.is_reading(), Ordering::SeqCst);
    app.manage(power);
}

#[cfg(target_os = "linux")]
pub fn start(app: &mut tauri::App, shared: Arc<Shared>) {
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        if watch_linux(&handle, &shared).await.is_err() {
            shared.monitor_ready.store(false, Ordering::SeqCst);
            shared.revoke(&handle);
        }
    });
}
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
async fn watch_linux(
    app: &tauri::AppHandle,
    shared: &Arc<Shared>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use futures_util::{
        StreamExt,
        future::{Either, select},
    };
    let connection = zbus::Connection::system().await?;
    let manager = zbus::Proxy::new(
        &connection,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .await?;
    let path: zbus::OwnedObjectPath = manager
        .call("GetSessionByPID", &(std::process::id(),))
        .await?;
    let session = zbus::Proxy::new(
        &connection,
        "org.freedesktop.login1",
        path,
        "org.freedesktop.login1.Session",
    )
    .await?;
    let mut sleep = manager.receive_signal("PrepareForSleep").await?;
    let mut lock = session.receive_signal("Lock").await?;
    let mut active = session.receive_property_changed::<bool>("Active").await;
    shared.monitor_ready.store(true, Ordering::SeqCst);
    loop {
        let sleep_or_lock = Box::pin(select(sleep.next(), lock.next()));
        match select(sleep_or_lock, active.next()).await {
            Either::Left((Either::Left((Some(_), _)) | Either::Right((Some(_), _)), _)) => {
                shared.revoke(app)
            }
            Either::Right((Some(change), _)) => {
                if !change.get().await? {
                    shared.revoke(app);
                }
            }
            _ => return Err("Se perdió la vigilancia de sesión".into()),
        }
    }
}
