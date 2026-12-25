//! Auditoría 12, menor 1: el controlador no se suelta sin la puerta ni con
//! una revocación por aplicar, tampoco cuando su dueño falla, vuelve sin
//! soltarlo o lo encontró envenenado. Cada prueba mira el almacén sin que
//! nadie más pase por el protocolo: lo que encuentra cerrado lo cerró quien
//! soltaba.
use super::*;
use crate::test_support::scratch;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

fn status() -> Action {
    action(r#"{"type":"status"}"#)
}

/// Cuenta las veces que un dueño va a soltar (`Leaving`) y deja preparada
/// una revocación para la primera.
fn revoking_at_the_first_leave(shared: &Shared) -> (Found, Arc<AtomicUsize>) {
    let (found, leaves) = (Found::default(), Arc::new(AtomicUsize::new(0)));
    let (noted, counted) = (found.clone(), leaves.clone());
    shared.probe.set(move |shared, reached| {
        if reached == Point::Leaving && counted.fetch_add(1, Ordering::SeqCst) == 0 {
            noted.lock().unwrap().push(shared.enforce_lock());
        }
    });
    (found, leaves)
}

/// La acción falla con el controlador tomado, después de que una revocación
/// lo encontrara ocupado: al deshacerse cierra el almacén y retira la
/// cámara, sin esperar al vigilante. El candado queda envenenado.
#[test]
fn failure_after_a_busy_revocation_closes_the_store_before_releasing() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let revoked = Found::default();
    let noted = revoked.clone();
    shared.probe.set(move |shared, reached| {
        if reached == Point::Begun {
            noted.lock().unwrap().push(shared.enforce_lock());
            // Sin mensaje: el fallo solo sirve para deshacer la acción.
            resume_unwind(Box::new(()));
        }
    });
    let failed = catch_unwind(AssertUnwindSafe(|| run_action(&shared, status())));
    assert!(failed.is_err());
    assert_eq!(found(&revoked), [RevokeLock::Busy]);
    assert!(shared.controller.unguarded().is_poisoned());
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
}

/// Sin revocación de por medio, la acción que falla con el almacén abierto
/// y la cámara concedida tampoco los deja así.
#[test]
fn failure_with_the_controller_taken_closes_the_store() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    shared.probe.set(|_, reached| {
        if reached == Point::Taken {
            resume_unwind(Box::new(()));
        }
    });
    let failed = catch_unwind(AssertUnwindSafe(|| run_action(&shared, status())));
    assert!(failed.is_err());
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
}

/// Un dueño que deja de existir sin soltar por la salida ordenada cierra el
/// almacén y retira la cámara, y el candado no queda envenenado.
#[test]
fn hold_dropped_without_releasing_closes_the_store() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    drop(Hold::waiting(&shared, shared.revocations()));
    assert!(!shared.controller.unguarded().is_poisoned());
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
}

/// La revocación que llega mientras ese dueño se destruye lo encuentra
/// tomado, y él no suelta hasta haberla visto: lo intenta dos veces.
#[test]
fn revocation_racing_a_hold_dropped_without_releasing_is_seen_by_it() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let (revoked, leaves) = revoking_at_the_first_leave(&shared);
    drop(Hold::waiting(&shared, shared.revocations()));
    assert_eq!(found(&revoked), [RevokeLock::Busy]);
    assert_eq!(leaves.load(Ordering::SeqCst), 2);
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
    assert_eq!(shared.enforce_lock(), RevokeLock::Locked);
}

/// La acción rechazada por el candado envenenado suelta como cualquier
/// dueño: la revocación que llega entonces lo encuentra tomado y la acción
/// no suelta sin verla.
#[test]
fn refusal_on_a_poisoned_controller_leaves_through_the_gate() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    poison(&shared);
    let (revoked, leaves) = revoking_at_the_first_leave(&shared);
    let refused = run_action(&shared, status());
    assert_eq!(refused.err(), Some(Rejection::ControllerPoisoned));
    assert_eq!(found(&revoked), [RevokeLock::Busy]);
    assert_eq!(leaves.load(Ordering::SeqCst), 2);
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
}

/// Lo mismo la vuelta del vigilante sobre un candado envenenado.
#[test]
fn watchdog_round_on_a_poisoned_controller_leaves_through_the_gate() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    poison(&shared);
    let (revoked, leaves) = revoking_at_the_first_leave(&shared);
    assert!(shared.settle_when_free());
    assert_eq!(found(&revoked), [RevokeLock::Busy]);
    assert_eq!(leaves.load(Ordering::SeqCst), 2);
    assert!(!store_is_open(&shared));
    assert!(!shared.reader_is_open());
}
