//! Auditoría 8, B1: mientras un diálogo nativo está abierto el candado del
//! controlador está suelto. Revocar cierra el almacén en el acto, las
//! acciones que protegen no esperan a la persona y las demás guardan turno.
use super::first_half::import;
use super::*;
use crate::test_support::scratch;
use sealedlines_desktop::{FileKind, Help, ImportReason, Refusal, payload::DialogLabel};
use sealedlines_diagnostics::testing::{capture, named};
use std::sync::mpsc::channel;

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
}

/// El vigilante tampoco espera al diálogo: con el almacén abierto y el
/// controlador libre responde que no está cerrado, y tras una revocación,
/// que sí.
#[test]
fn watchdog_settles_the_session_with_a_dialog_open() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let dialog = OpenDialog {
        meanwhile: || {
            assert!(!shared.settle_when_free(), "abierto y libre");
            assert_eq!(shared.enforce_lock(), RevokeLock::Locked);
            assert!(shared.settle_when_free(), "cerrado por la revocación");
        },
        chosen: None,
    };
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert!(view.locked);
}

/// La revocación llega cuando ya se miró y el diálogo va a abrirse: encuentra
/// el controlador libre y cierra en el acto. El diálogo se abre sobre una
/// sesión cerrada, que es lo único que no se puede impedir sin retener el
/// candado ante la persona, y lo que elija no se importa.
#[test]
fn revocation_just_before_the_dialog_opens_discards_the_answer() {
    let (temp, root) = scratch();
    let shared = unlocked(&root);
    let revoked = revoking_at(&shared, Point::Asking, 1);
    let opened = AtomicUsize::new(0);
    let dialog = OpenDialog {
        meanwhile: || {
            opened.fetch_add(1, Ordering::SeqCst);
            assert!(!store_is_open(&shared));
        },
        chosen: Some(transcript(&temp)),
    };
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert_eq!(opened.load(Ordering::SeqCst), 1, "el diálogo se abrió");
    assert_eq!(found(&revoked), [RevokeLock::Locked]);
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
}

/// La revocación llega con el diálogo ya contestado y antes de que la
/// segunda mitad tome el controlador: cierra ella y la respuesta se descarta.
#[test]
fn revocation_after_the_answer_and_before_the_second_half_discards_it() {
    let (temp, root) = scratch();
    let shared = unlocked(&root);
    let revoked = revoking_at(&shared, Point::Answered, 1);
    let dialog = OpenDialog {
        meanwhile: || assert!(store_is_open(&shared)),
        chosen: Some(transcript(&temp)),
    };
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert_eq!(found(&revoked), [RevokeLock::Locked]);
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
    assert!(!store_is_open(&shared));
}

/// La revocación encuentra el controlador tomado por la segunda mitad, antes
/// de que conteste al núcleo o cuando ya va a soltarlo: la segunda mitad
/// termina lo suyo y cierra el almacén antes de soltar.
#[test]
fn revocation_during_the_second_half_is_applied_before_releasing() {
    for (point, nth) in [(Point::Resuming, 1), (Point::Leaving, 3)] {
        let (temp, root) = scratch();
        let shared = unlocked(&root);
        let revoked = revoking_at(&shared, point, nth);
        let dialog = OpenDialog {
            meanwhile: || {},
            chosen: Some(transcript(&temp)),
        };
        let view = run_with(&shared, import(), &dialog).unwrap();
        assert_eq!(found(&revoked), [RevokeLock::Busy], "{point:?}");
        assert!(view.locked, "{point:?}");
        assert!(view.error.is_none(), "la importación terminó: {point:?}");
        assert!(!store_is_open(&shared), "{point:?}");
    }
}

/// Auditoría 11, menor 2: cerrar por una revocación no borra lo que le pasó
/// a la acción. La importación de un archivo ilegible sale con su fallo, su
/// código y su ayuda aunque la sesión se revoque durante la segunda mitad.
#[test]
fn refused_import_racing_a_revocation_keeps_its_help() {
    let (temp, root) = scratch();
    let shared = unlocked(&root);
    let unreadable = temp.path().join("roto.txt");
    std::fs::write(&unreadable, b"\xff\xfe").unwrap();
    let revoked = revoking_at(&shared, Point::Resuming, 1);
    let dialog = OpenDialog {
        meanwhile: || {},
        chosen: Some(unreadable),
    };
    let view = run_with(&shared, import(), &dialog).unwrap();
    assert_eq!(found(&revoked), [RevokeLock::Busy]);
    assert!(view.locked);
    assert_eq!(
        (view.error, view.error_code),
        (Some(Refusal::ImportEncoding), Some("IMP_ENCODING"))
    );
    let reason = ImportReason::Encoding;
    assert_eq!(view.help, Some(Help::Import { reason }));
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

/// Una acción corriente, detenida a media ejecución en otro hilo, mientras
/// `meanwhile` hace lo suyo con `paused`. Devuelve si la acción salió con el
/// almacén cerrado.
fn with_an_action_in_progress(shared: &Shared, paused: &Paused, meanwhile: impl FnOnce()) -> bool {
    std::thread::scope(|scope| {
        let acting = scope.spawn(|| run_action(shared, action(r#"{"type":"status"}"#)));
        paused.started.recv_timeout(SOON).unwrap();
        meanwhile();
        acting.join().unwrap().unwrap().locked
    })
}

/// Sin diálogo de por medio el candado solo está ocupado lo que dura una
/// acción. Cuando el sistema espera para suspender o para cerrar la sesión,
/// la revocación de producción aguarda a que termine: es la acción la que
/// cierra el almacén antes de soltar el controlador, y la revocación vuelve
/// con él cerrado, sin dejar nada pendiente en el registro.
#[test]
fn revocation_before_sleep_waits_for_the_action_in_progress() {
    for waited in [reason::SUSPEND, reason::SESSION_END] {
        let (_temp, root) = scratch();
        let shared = unlocked(&root);
        let paused = pausing(&shared, true);
        let locked = with_an_action_in_progress(&shared, &paused, || {
            let (outcome, events) = capture(|| shared.revoke_unannounced(waited));
            assert_eq!(outcome, RevokeLock::Locked, "{waited}");
            assert!(named(&events, "session.revoke_pending").is_empty());
            assert_eq!(named(&events, "session.revoked").len(), 1);
        });
        assert_eq!(paused.waits.load(Ordering::SeqCst), 1, "{waited}");
        assert!(locked, "la acción salió cerrada: {waited}");
        assert!(!store_is_open(&shared));
    }
}

/// Si la acción no termina dentro del plazo de la plataforma, la revocación
/// de producción no se queda esperando, y es ella quien lo dice. La acción
/// cierra el almacén igualmente en cuanto termina, sin que nadie más tenga
/// que pasar.
#[test]
fn revocation_before_sleep_gives_up_after_its_patience_and_says_so() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let paused = pausing(&shared, false);
    let patience = reason::patience(reason::SUSPEND, reason::HOST).unwrap();
    let locked = with_an_action_in_progress(&shared, &paused, || {
        let asked = Instant::now();
        let (outcome, events) = capture(|| shared.revoke_unannounced(reason::SUSPEND));
        assert!(asked.elapsed() >= patience, "esperó su plazo entero");
        assert_eq!(outcome, RevokeLock::Busy);
        let pending = named(&events, "session.revoke_pending");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0]["level"], "WARN");
        assert_eq!(pending[0]["reason"], "suspend");
        paused.resume.send(()).unwrap();
    });
    assert_eq!(paused.waits.load(Ordering::SeqCst), 1);
    assert!(locked);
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
    // Y es el escrito: un segundo menos deja sin terminar una acción que
    // habría cabido, y uno más apura el margen del sistema.
    let secs = |reason, host| patience(reason, host).map(|wait| wait.as_millis());
    assert_eq!(secs(SUSPEND, Host::Windows), Some(1000));
    assert_eq!(secs(SESSION_END, Host::Windows), Some(2000));
    assert_eq!(secs(SUSPEND, Host::Other), Some(3000));
    assert_eq!(secs(SESSION_END, Host::Other), Some(3000));
    let host = if cfg!(target_os = "windows") {
        Host::Windows
    } else {
        Host::Other
    };
    assert_eq!(reason::HOST, host);
}
