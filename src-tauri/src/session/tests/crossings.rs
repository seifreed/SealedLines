//! Auditoría 11, B1: los cruces de una revocación con quien tiene, o va a
//! tener, el controlador, uno a uno y sin azar (la tabla de la decisión
//! 0045). Cada prueba intercala la revocación en un punto de pausa del
//! protocolo y comprueba dos cosas: cómo encontró el controlador y que,
//! terminados los dos, el almacén está cerrado sin que nadie más pase. Los
//! cruces de la acción que pregunta están en `first_half.rs` y `asking.rs`.
use super::first_half::trapped;
use super::*;
use crate::test_support::scratch;

fn status() -> Action {
    action(r#"{"type":"status"}"#)
}

/// Abre el almacén que ya existe.
fn open_store() -> Action {
    action(&format!(
        r#"{{"type":"unlock","phrase":"{PHRASE}","confirmation":null}}"#
    ))
}

/// Estado compartido con el almacén de la fuente creado y vuelto a cerrar:
/// lo siguiente que lo abra es un desbloqueo.
fn relocked(root: &Path) -> Arc<Shared> {
    let shared = unlocked(root);
    assert!(
        run_action(&shared, action(r#"{"type":"lock"}"#))
            .unwrap()
            .locked
    );
    shared
}

/// El desbloqueo, con una revocación intercalada en `point`. Devuelve cómo
/// encontró el controlador, tras comprobar que el almacén no queda abierto.
fn unlock_revoked_at(point: Point) -> Vec<RevokeLock> {
    let (_temp, root) = scratch();
    let shared = relocked(&root);
    let revoked = revoking_at(&shared, point, 1);
    let view = run_action(&shared, open_store()).unwrap();
    assert!(view.locked, "{point:?}");
    assert!(view.error.is_none(), "{point:?}");
    assert!(!store_is_open(&shared), "{point:?}");
    assert!(!shared.reader_is_open(), "{point:?}");
    found(&revoked)
}

/// La revocación anterior a la acción encuentra el controlador libre y
/// cierra ella. El desbloqueo que la persona pide después abre una sesión
/// nueva, que nadie cierra por una revocación ya aplicada.
#[test]
fn revocation_before_an_action_does_not_close_the_session_it_opens() {
    let (_temp, root) = scratch();
    let shared = relocked(&root);
    assert_eq!(shared.enforce_lock(), RevokeLock::Locked);
    assert!(!run_action(&shared, open_store()).unwrap().locked);
    assert!(store_is_open(&shared));
    assert!(!shared.settle_when_free());
    assert!(!run_action(&shared, status()).unwrap().locked);
}

/// La acción ya entró y aún no tiene el controlador: la revocación lo
/// encuentra libre y cierra. El desbloqueo, que era anterior a ella, no deja
/// abierto lo que abre.
#[test]
fn revocation_after_the_action_entered_closes_what_it_opens() {
    assert_eq!(unlock_revoked_at(Point::Entered), [RevokeLock::Locked]);
}

/// La reproducción del informe: la revocación llega con el controlador
/// recién tomado y el desbloqueo sin empezar. Lo encuentra ocupado, y el
/// desbloqueo cierra lo que abrió antes de soltarlo.
#[test]
fn revocation_between_taking_the_controller_and_unlocking_is_not_lost() {
    assert_eq!(unlock_revoked_at(Point::Taken), [RevokeLock::Busy]);
}

/// Con el almacén recién abierto y el controlador aún tomado.
#[test]
fn revocation_after_unlocking_and_before_settling_is_not_lost() {
    assert_eq!(unlock_revoked_at(Point::Begun), [RevokeLock::Busy]);
}

/// Cuando el desbloqueo ya iba a soltar el controlador con el almacén
/// abierto: no puede soltarlo sin verla.
#[test]
fn revocation_racing_the_release_of_the_unlock_is_not_lost() {
    assert_eq!(unlock_revoked_at(Point::Leaving), [RevokeLock::Busy]);
}

/// Mientras el desbloqueo deriva la clave, dentro del núcleo.
#[test]
fn revocation_while_the_store_is_being_opened_is_not_lost() {
    let (_temp, root) = scratch();
    let (shared, trap) = trapped(root);
    assert!(
        run_action(&shared, action(r#"{"type":"lock"}"#))
            .unwrap()
            .locked
    );
    trap.armed.store(true, Ordering::SeqCst);
    let view = run_action(&shared, open_store()).unwrap();
    assert_eq!(*trap.found.lock().unwrap(), [RevokeLock::Busy]);
    assert!(view.locked);
    assert!(!store_is_open(&shared));
}

/// Un desbloqueo que estaba en cola detrás de otra acción cuando llegó la
/// revocación: entró antes que ella y toma el controlador después de que la
/// otra la aplicara. No abre una sesión que sobreviva a la revocación.
#[test]
fn unlock_queued_behind_a_revoked_action_does_not_stay_open() {
    let (_temp, root) = scratch();
    let shared = relocked(&root);
    let once = AtomicBool::new(true);
    shared.probe.set(move |shared, point| {
        if point == Point::Entered && once.swap(false, Ordering::SeqCst) {
            let revoked = revoking_at(shared, Point::Begun, 1);
            assert!(run_action(shared, status()).unwrap().locked);
            assert_eq!(found(&revoked), [RevokeLock::Busy]);
        }
    });
    let view = run_action(&shared, open_store()).unwrap();
    assert!(view.locked);
    assert!(!store_is_open(&shared));
}

/// Una acción que entró antes de la revocación y encuentra el almacén
/// abierto por una sesión posterior no trabaja sobre él: lo cierra antes de
/// empezar y responde como ante un almacén cerrado.
#[test]
fn action_older_than_a_revocation_does_not_work_on_a_later_session() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let once = AtomicBool::new(true);
    shared.probe.set(move |shared, point| {
        if point == Point::Entered && once.swap(false, Ordering::SeqCst) {
            assert_eq!(shared.enforce_lock(), RevokeLock::Locked);
            assert!(!run_action(shared, open_store()).unwrap().locked);
        }
    });
    let view = run_action(&shared, action(r#"{"type":"list","page":0}"#)).unwrap();
    assert!(view.locked);
    assert_eq!(view.error_code, Some("UI_LOCKED"));
    assert!(!store_is_open(&shared));
}

/// Una acción con el lector abierto, que al terminar concedería la cámara,
/// con la revocación intercalada en `point`.
fn status_revoked_at(point: Point) -> Vec<RevokeLock> {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let revoked = revoking_at(&shared, point, 1);
    let view = run_action(&shared, status()).unwrap();
    assert!(view.locked, "{point:?}");
    assert!(!shared.reader_is_open(), "{point:?}");
    assert!(!store_is_open(&shared), "{point:?}");
    found(&revoked)
}

/// Auditoría 6, hallazgo 7, y auditoría 10, B3: la revocación que llega
/// mientras una acción tiene el controlador, en cualquier punto, cierra el
/// almacén antes de que lo suelte y no deja la cámara concedida.
#[test]
fn revocation_during_an_action_never_leaves_the_camera_granted() {
    assert_eq!(status_revoked_at(Point::Taken), [RevokeLock::Busy]);
    assert_eq!(status_revoked_at(Point::Begun), [RevokeLock::Busy]);
    assert_eq!(status_revoked_at(Point::Leaving), [RevokeLock::Busy]);
}

/// La que llega cuando la acción ya soltó el controlador lo encuentra libre
/// y cierra en el acto: no hay «después de la última mirada».
#[test]
fn revocation_after_an_action_closes_at_once() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    assert!(!run_action(&shared, status()).unwrap().locked);
    assert!(shared.reader_is_open());
    assert_eq!(shared.enforce_lock(), RevokeLock::Locked);
    assert!(!shared.reader_is_open());
    assert!(!store_is_open(&shared));
}

/// La cámara se retira en el momento de revocar, aunque el controlador
/// esté tomado y el almacén siga abierto hasta que su dueño lo suelte.
#[test]
fn revocation_withdraws_the_camera_at_once_even_with_the_controller_taken() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    shared.probe.set(|shared, point| {
        if point == Point::Begun {
            assert!(shared.reader_is_open());
            assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
            assert!(!shared.reader_is_open());
        }
    });
    assert!(run_action(&shared, status()).unwrap().locked);
    assert!(!shared.reader_is_open());
}

/// Dos revocaciones seguidas mientras una acción tiene el controlador: las
/// dos lo encuentran tomado y la acción cierra.
#[test]
fn revocations_in_a_row_during_an_action_are_both_applied() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    shared.probe.set(|shared, point| {
        if point == Point::Begun {
            assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
            assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
        }
    });
    assert!(run_action(&shared, status()).unwrap().locked);
    assert!(!store_is_open(&shared));
}

/// Una revocación llega mientras otra, que encontró el controlador libre,
/// está cerrando: la segunda lo encuentra tomado por la primera, que no lo
/// suelta sin verla.
#[test]
fn revocation_during_another_revocation_finds_it_closing() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let second = revoking_at(&shared, Point::Leaving, 1);
    assert_eq!(shared.enforce_lock(), RevokeLock::Locked);
    assert_eq!(found(&second), [RevokeLock::Busy]);
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
}

/// El vigilante va a contar las revocaciones y a probar el controlador: la
/// revocación lo encuentra libre y cierra, y el vigilante lo ve cerrado.
#[test]
fn revocation_before_the_watchdog_takes_the_controller_closes_at_once() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let revoked = revoking_at(&shared, Point::Watching, 1);
    assert!(shared.settle_when_free());
    assert_eq!(found(&revoked), [RevokeLock::Locked]);
    assert!(!shared.reader_is_open());
}

/// La revocación llega justo antes de la vuelta del vigilante y, también
/// antes de ella, la persona vuelve a abrir. La vuelta cuenta y prueba el
/// candado en el mismo tramo de puerta, así que esa revocación ya está en
/// su cuenta: no cierra la sesión que se abrió después (auditoría 12,
/// menor 2).
#[test]
fn revocation_before_the_watchdog_round_does_not_close_a_later_session() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let revoked = Found::default();
    let (passed, noted) = (AtomicUsize::new(0), revoked.clone());
    shared.probe.set(move |shared, reached| {
        if reached == Point::Watching && passed.fetch_add(1, Ordering::SeqCst) == 0 {
            noted.lock().unwrap().push(shared.enforce_lock());
            assert!(!run_action(shared, open_store()).unwrap().locked);
        }
    });
    assert!(!shared.settle_when_free());
    assert_eq!(found(&revoked), [RevokeLock::Locked]);
    assert!(store_is_open(&shared));
}

/// El vigilante tiene el controlador y va a soltarlo con la cámara
/// concedida: la revocación lo encuentra tomado y el vigilante cierra.
#[test]
fn revocation_during_the_watchdog_round_is_applied_by_it() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let revoked = revoking_at(&shared, Point::Leaving, 1);
    assert!(shared.settle_when_free());
    assert_eq!(found(&revoked), [RevokeLock::Busy]);
    assert!(!shared.reader_is_open());
    assert!(!store_is_open(&shared));
}

/// Con una acción a medias el vigilante no toca nada y responde que el
/// almacén no está cerrado: la acción dejará el estado.
#[test]
fn watchdog_does_not_touch_a_session_with_an_action_in_progress() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    shared.probe.set(|shared, point| {
        if matches!(point, Point::Taken | Point::Begun | Point::Leaving) {
            assert!(!shared.settle_when_free(), "{point:?}");
        }
    });
    assert!(!run_action(&shared, status()).unwrap().locked);
    assert!(shared.reader_is_open());
    assert!(store_is_open(&shared));
}
