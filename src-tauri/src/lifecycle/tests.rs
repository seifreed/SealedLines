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

/// Lo que `attend_events` revoca, en orden, y si el aviso que acompañaba a
/// cada revocación ya estaba contestado cuando se hizo.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn attended(
    events: Vec<rightkit_power::Event>,
    display: super::Display,
    watched: &rightkit_power::Ack,
) -> Vec<(&'static str, bool)> {
    let mut revoked = Vec::new();
    super::attend_events(events, display, |reason| {
        revoked.push((reason, watched.is_done()));
    });
    revoked
}

/// Pantallas encendidas antes y ahora.
#[cfg(any(target_os = "macos", target_os = "windows"))]
const LIT: super::Display = super::Display {
    was_off: false,
    is_off: false,
};

/// Auditoría 9, B3: el sistema retiene el cierre de sesión hasta recibir la
/// respuesta. Se revoca antes de contestar, y se contesta siempre.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn session_end_is_revoked_before_the_system_gets_its_answer() {
    use crate::ipc::reason;
    use rightkit_power::{Ack, Event};
    let ack = Ack::default();
    let revoked = attended(vec![Event::EndingSession(ack.clone())], LIT, &ack);
    assert_eq!(revoked, [(reason::SESSION_END, false)]);
    assert!(ack.is_done());
}

/// La suspensión ya la revocó su aviso inmediato: aquí solo se contesta, y
/// queda anotado qué aviso se atendió.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn suspension_is_answered_without_revoking_again() {
    use rightkit_power::{Ack, Event};
    use sealedlines_diagnostics::testing::{capture, named};
    let (suspending, ending) = (Ack::default(), Ack::default());
    let events = vec![
        Event::Suspending(suspending.clone()),
        Event::EndingSession(ending.clone()),
    ];
    let (revoked, logged) = capture(|| attended(events, LIT, &suspending));
    // Al revocar por el cierre de sesión la suspensión ya estaba contestada.
    assert_eq!(revoked, [(crate::ipc::reason::SESSION_END, true)]);
    assert!(suspending.is_done() && ending.is_done());
    let kinds: Vec<_> = named(&logged, "session.power_event_acknowledged")
        .iter()
        .map(|event| event["kind"].clone())
        .collect();
    assert_eq!(kinds, ["suspending", "ending_session"]);
}

/// Cada aviso que revoca lo hace en su orden; volver no revoca y no hay
/// nada que contestar.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn pending_events_revoke_in_the_order_they_arrived() {
    use crate::ipc::reason;
    use rightkit_power::{Ack, Event};
    let events = vec![
        Event::Resumed,
        Event::Locked,
        Event::Unlocked,
        Event::SessionInactive,
        Event::SessionActive,
    ];
    let unanswered = Ack::default();
    let revoked = attended(events, LIT, &unanswered);
    assert_eq!(
        revoked,
        [
            (reason::SESSION_LOCK, false),
            (reason::SESSION_INACTIVE, false)
        ]
    );
    assert!(!unanswered.is_done());
}

/// Las pantallas que acaban de apagarse revocan, después de los avisos y
/// aunque no haya ninguno; apagadas desde antes, o encendidas, no.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn display_going_off_revokes_after_the_pending_events() {
    use super::Display;
    use crate::ipc::reason;
    use rightkit_power::{Ack, Event};
    let ack = Ack::default();
    let went_off = Display {
        was_off: false,
        is_off: true,
    };
    let reasons = |events, display| -> Vec<_> {
        let revoked = attended(events, display, &ack);
        revoked.into_iter().map(|(reason, _)| reason).collect()
    };
    assert_eq!(reasons(vec![], went_off), [reason::DISPLAY_OFF]);
    assert_eq!(
        reasons(vec![Event::Locked], went_off),
        [reason::SESSION_LOCK, reason::DISPLAY_OFF]
    );
    let still_off = Display {
        was_off: true,
        is_off: true,
    };
    let back_on = Display {
        was_off: true,
        is_off: false,
    };
    for display in [still_off, back_on, LIT] {
        assert!(reasons(vec![], display).is_empty());
    }
}
