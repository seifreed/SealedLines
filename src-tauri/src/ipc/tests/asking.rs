//! Auditoría 8, B1: mientras un diálogo nativo está abierto el candado del
//! controlador está suelto. Revocar cierra el almacén en el acto, las
//! acciones que protegen no esperan a la persona y las demás guardan turno.
use super::*;
use crate::test_support::scratch;
use sealedlines_desktop::{FileKind, payload::DialogLabel};
use sealedlines_diagnostics::testing::{capture, named};
use std::sync::mpsc::channel;

/// Margen para que otro hilo termine lo que no debe esperar a nadie.
const SOON: Duration = Duration::from_secs(10);

/// La acción que abre el diálogo de elegir una conversación.
fn import() -> Action {
    action(r#"{"type":"import","filter":"Filtro ficticio"}"#)
}

/// Diálogo de pega: mientras está «abierto» ocurre lo que la prueba diga, y
/// después la persona elige `chosen`.
struct OpenDialog<F: Fn()> {
    meanwhile: F,
    chosen: Option<PathBuf>,
}
impl<F: Fn()> Dialogs for OpenDialog<F> {
    fn open(&self, _: FileKind, _: &DialogLabel) -> Option<PathBuf> {
        (self.meanwhile)();
        self.chosen.clone()
    }
    fn save(&self, _: Option<&str>) -> Option<PathBuf> {
        (self.meanwhile)();
        self.chosen.clone()
    }
}

/// Conversación sintética que la persona elegiría en el diálogo.
fn transcript(temp: &tempfile::TempDir) -> PathBuf {
    let chat = temp.path().join("chat.txt");
    std::fs::write(&chat, "21/12/26, 9:15 - Iris: Mensaje ficticio\n").unwrap();
    chat
}

/// La revocación que llega con el diálogo abierto encuentra el candado
/// libre: cierra el almacén en ese momento, no cuando la persona contesta.
/// Lo que elige después no se importa.
#[test]
fn revocation_with_a_dialog_open_closes_the_store_at_once() {
    let (temp, root) = scratch();
    let shared = unlocked(&root);
    let dialog = OpenDialog {
        meanwhile: || {
            assert!(store_is_open(&shared));
            assert_eq!(shared.enforce_lock(), RevokeLock::Locked);
            assert!(!store_is_open(&shared));
        },
        chosen: Some(transcript(&temp)),
    };
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
    assert!(!shared.revoked.load(Ordering::SeqCst));
}

/// El vigilante tampoco espera al diálogo: aplica lo pendiente y ve el
/// almacén cerrado.
#[test]
fn watchdog_settles_the_session_with_a_dialog_open() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let dialog = OpenDialog {
        meanwhile: || {
            assert!(!shared.settle_when_free(), "abierto y libre");
            shared.revoked.store(true, Ordering::SeqCst);
            assert!(shared.settle_when_free(), "revocación pendiente aplicada");
        },
        chosen: None,
    };
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert!(view.locked);
}

/// Bloquear no guarda turno: se ejecuta con el diálogo abierto.
#[test]
fn protective_action_does_not_wait_for_the_dialog() {
    let (temp, root) = scratch();
    let shared = unlocked(&root);
    let dialog = OpenDialog {
        meanwhile: || {
            let (done, locked) = channel();
            let other = shared.clone();
            std::thread::spawn(move || {
                let view = run_action(&other, action(r#"{"type":"lock"}"#));
                done.send(view.is_ok_and(|view| view.locked)).ok();
            });
            assert_eq!(locked.recv_timeout(SOON), Ok(true), "sin esperar turno");
        },
        chosen: Some(transcript(&temp)),
    };
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
}

/// Las demás acciones de la persona guardan turno hasta que el diálogo se
/// cierra, como cuando el candado duraba toda la acción.
#[test]
fn other_actions_wait_their_turn_while_the_dialog_is_open() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let (done, listed) = channel();
    let waiting = std::sync::Mutex::new(None);
    let dialog = OpenDialog {
        meanwhile: || {
            let (other, done) = (shared.clone(), done.clone());
            *waiting.lock().unwrap() = Some(std::thread::spawn(move || {
                let view = run_action(&other, action(r#"{"type":"list","page":0}"#));
                done.send(view.is_ok_and(|view| view.error.is_none())).ok();
            }));
            let early = listed.recv_timeout(Duration::from_millis(200));
            assert!(early.is_err(), "la lista espera al diálogo");
        },
        chosen: None,
    };
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert!(!view.locked);
    assert_eq!(listed.recv_timeout(SOON), Ok(true));
    let thread = waiting.lock().unwrap().take().unwrap();
    thread.join().unwrap();
}

/// Sin diálogo de por medio el candado solo está ocupado lo que dura una
/// acción. Cuando el sistema espera para suspender, la revocación aguarda a
/// que termine y deja el almacén cerrado antes de volver.
#[test]
fn revocation_before_sleep_waits_for_the_action_in_progress() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let (started, has_started) = channel();
    let acting = shared.clone();
    let action_in_progress = std::thread::spawn(move || {
        let controller = acting.controller.lock().unwrap();
        started.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(150));
        drop(controller);
    });
    has_started.recv_timeout(SOON).unwrap();
    assert_eq!(shared.enforce_lock_within(SOON), RevokeLock::Locked);
    assert!(!store_is_open(&shared));
    action_in_progress.join().unwrap();
}

/// Si la acción no termina dentro del plazo, la revocación no se queda
/// esperando: deja la marca, y lo dice.
#[test]
fn revocation_before_sleep_gives_up_after_its_patience_and_says_so() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let busy = shared.controller.lock().unwrap();
    let (outcome, events) = capture(|| {
        let outcome = shared.enforce_lock_within(Duration::from_millis(60));
        log_revoke(reason::SUSPEND, outcome);
        outcome
    });
    assert_eq!(outcome, RevokeLock::Busy);
    let pending = named(&events, "session.revoke_pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["level"], "WARN");
    assert_eq!(pending[0]["reason"], "suspend");
    drop(busy);
    assert!(shared.settle_when_free());
    assert!(!store_is_open(&shared));
}

/// Solo se aguarda cuando el sistema espera a la aplicación: al suspender y
/// al cerrar la sesión, en cualquier sistema.
#[test]
fn only_sleep_and_session_end_are_worth_waiting_for() {
    for host in [reason::Host::Windows, reason::Host::Other] {
        for waited in [reason::SUSPEND, reason::SESSION_END] {
            assert!(reason::patience(waited, host).is_some(), "{waited}");
        }
        for immediate in [
            reason::WINDOW_CLOSED,
            reason::SESSION_LOCK,
            reason::SESSION_INACTIVE,
            reason::MONITOR_LOST,
            reason::DISPLAY_OFF,
            reason::POWER_MONITOR,
        ] {
            assert_eq!(reason::patience(immediate, host), None, "{immediate}");
        }
    }
}

/// Auditoría 9, menor 1: el plazo cabe en lo que cada sistema concede.
/// Windows da unos dos segundos al aviso de suspensión y retiene tres el
/// cierre de sesión (`rightkit-power` 0.2.0); logind, cinco por omisión.
#[test]
fn patience_fits_in_what_each_system_grants() {
    use reason::{Host, SESSION_END, SUSPEND, patience};
    let within = |reason, host, granted: u64| {
        patience(reason, host).is_some_and(|wait| wait < Duration::from_secs(granted))
    };
    assert!(within(SUSPEND, Host::Windows, 2));
    assert!(within(SESSION_END, Host::Windows, 3));
    assert!(within(SUSPEND, Host::Other, 5));
    assert!(within(SESSION_END, Host::Other, 5));
    let host = if cfg!(target_os = "windows") {
        Host::Windows
    } else {
        Host::Other
    };
    assert_eq!(reason::HOST, host);
}
