#[test]
fn native_power_monitor_starts() {
    let power = rightkit_power::Power::spawn(|| {});
    assert!(power.is_reading());
}

/// La vigilancia de Linux se lanza como en producción (tarea en segundo
/// plano). Sin logind no llega a establecerse: no avisa de que está lista,
/// no revoca por su cuenta y deja anotado el paso que falló.
#[test]
fn la_vigilancia_de_linux_falla_cerrada_sin_logind() {
    use sealedlines_diagnostics::testing::{capture, named};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let (on_ready, on_revoke) = (calls.clone(), calls.clone());
    let watch = super::watch_linux(
        move || {
            on_ready.fetch_add(1, Ordering::SeqCst);
        },
        move |_| {
            on_revoke.fetch_add(1, Ordering::SeqCst);
        },
    );
    // En Linux la tarea se entrega a otro hilo: el futuro debe poder enviarse.
    fn assert_send<T: Send>(_: &T) {}
    assert_send(&watch);
    let (outcome, events) = capture(|| tauri::async_runtime::block_on(watch));
    let step = outcome.expect_err("macOS no tiene logind");
    let step = step.name();
    assert!(["connect", "session"].contains(&step), "{step}");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let failed = named(&events, "session.monitor_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["level"], "WARN");
    assert_eq!(failed[0]["step"], step);
    assert!(named(&events, "session.monitor_ready").is_empty());
}
