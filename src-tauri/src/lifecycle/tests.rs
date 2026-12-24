//! Vigilancia de sesión: qué señal revoca, decidido sin sistema, y el
//! arranque del monitor nativo.
#[cfg(target_os = "macos")]
#[test]
fn native_power_monitor_starts() {
    let power = rightkit_power::Power::spawn(|| {});
    assert!(power.is_reading());
}

/// La vigilancia de Linux se lanza como en producción (tarea en segundo
/// plano). Sin logind no llega a establecerse: no avisa de que está lista,
/// no revoca por su cuenta y deja anotado el paso que falló.
#[cfg(target_os = "macos")]
#[test]
fn linux_watch_fails_closed_without_logind() {
    use sealedlines_diagnostics::testing::{capture, named};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let (on_ready, on_revoke) = (calls.clone(), calls.clone());
    let watch = super::logind::watch_linux(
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

/// Auditoría 6, hallazgo 4: GNOME y KDE bloquean la pantalla sin pasar por
/// la señal `Lock` de logind; lo que cambia es `LockedHint`, y revoca igual.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn desktop_screen_lock_revokes_like_the_logind_lock_signal() {
    use super::logind::{SessionSignal, revoking_signal};
    use crate::ipc::reason;
    assert_eq!(
        revoking_signal(SessionSignal::LockedHint(true)),
        Some(reason::SESSION_LOCK)
    );
    assert_eq!(
        revoking_signal(SessionSignal::Lock),
        Some(reason::SESSION_LOCK)
    );
}

/// Cada señal de logind, con su motivo: dejar el equipo revoca; volver, no.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn logind_signals_revoke_only_when_the_person_leaves() {
    use super::logind::{SessionSignal, revoking_signal};
    use crate::ipc::reason;
    for (signal, expected) in [
        (SessionSignal::Sleep, Some(reason::SUSPEND)),
        (SessionSignal::Active(false), Some(reason::SESSION_INACTIVE)),
        (SessionSignal::Active(true), None),
        (SessionSignal::LockedHint(false), None),
    ] {
        assert_eq!(revoking_signal(signal), expected, "{signal:?}");
    }
}

/// Auditoría 6, hallazgo 5: del monitor de macOS y Windows solo revoca lo
/// que dice que la persona deja el equipo. Volver no revoca, y la suspensión
/// ya la revocó su aviso inmediato.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn power_events_revoke_only_when_the_person_leaves() {
    use super::revoking_reason;
    use crate::ipc::reason;
    use rightkit_power::{Ack, Event};
    for (event, expected) in [
        (Event::Locked, Some(reason::SESSION_LOCK)),
        (Event::SessionInactive, Some(reason::SESSION_INACTIVE)),
        (
            Event::EndingSession(Ack::default()),
            Some(reason::SESSION_END),
        ),
        (Event::Suspending(Ack::default()), None),
        (Event::Resumed, None),
        (Event::Unlocked, None),
        (Event::SessionActive, None),
    ] {
        assert_eq!(revoking_reason(&event), expected, "{event:?}");
    }
}

/// Enchufar el cargador o el ahorro de energía cambian el estado que lee el
/// monitor, pero no son un aviso: solo revoca el paso de pantallas
/// encendidas a apagadas, una vez.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn display_revokes_once_when_it_goes_off() {
    use super::display_went_off;
    assert!(display_went_off(false, true));
    assert!(!display_went_off(true, true));
    assert!(!display_went_off(true, false));
    assert!(!display_went_off(false, false));
}
