//! Carreras entre una acción y una revocación, con hilos de verdad. Cada
//! prueba suelta los dos a la vez desde una barrera, muchas veces, y
//! comprueba lo que tiene que ser cierto cuando ambos han terminado, sea
//! cual sea el orden en que se cruzaron: la cámara no queda concedida y la
//! revocación no se pierde (auditoría 10, B3 y menor 1).
use super::first_half::{CountedDialog, import};
use super::*;
use crate::test_support::scratch;
use std::sync::{Barrier, atomic::AtomicUsize};

/// Cruces de la carrera que no abre ningún almacén: los suficientes para
/// que una ventana de nanosegundos se dé muchas veces.
const TIGHT_ROUNDS: usize = 200_000;
/// Desfases distintos, en vueltas de espera activa, con los que la acción
/// sale respecto de la revocación: barren el cruce de una con otra.
const STAGGERS: usize = 64;
/// Cruces de las que abren un almacén en cada vuelta, que derivan su clave.
const STORE_ROUNDS: usize = 8;
/// Señal de que no quedan más vueltas.
const NO_MORE_ROUNDS: usize = usize::MAX;

/// Hilo que revoca una vez por vuelta: espera, sin dormirse, a que `round`
/// cambie, revoca y anota en `done` la vuelta que atendió. Encuentra siempre
/// el controlador tomado, porque la prueba lo tiene.
fn revoke_each_round(shared: &Shared, round: &AtomicUsize, done: &AtomicUsize) {
    let mut attended = 0;
    loop {
        let current = round.load(Ordering::SeqCst);
        if current == NO_MORE_ROUNDS {
            return;
        }
        if current == attended {
            std::hint::spin_loop();
            continue;
        }
        attended = current;
        assert_eq!(shared.enforce_lock(), RevokeLock::Busy);
        done.store(attended, Ordering::SeqCst);
    }
}

/// Auditoría 10, B3. `settle` publica el permiso de cámara de la vista del
/// lector mientras llega una revocación que encuentra el controlador
/// tomado. Terminadas las dos, la cámara no está concedida, y la revocación
/// o se aplicó o sigue marcada para el siguiente que tome el controlador.
///
/// Los dos hilos esperan sin dormirse y la acción sale con un desfase que
/// cambia en cada vuelta, para que sus escrituras se crucen de todas las
/// maneras. Con el orden anterior de `enforce_lock` (retirar el permiso y
/// después dejar la marca) esta prueba falla.
#[test]
fn settle_racing_a_revocation_never_leaves_the_camera_granted() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let mut controller = shared.controller.lock().unwrap();
    let reader = controller.view();
    assert!(reader_open(&reader));
    let (round, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        scope.spawn(|| revoke_each_round(&shared, &round, &done));
        for current in 1..=TIGHT_ROUNDS {
            shared.revoked.store(false, Ordering::SeqCst);
            let view = reader.clone();
            round.store(current, Ordering::SeqCst);
            for _ in 0..current % STAGGERS {
                std::hint::spin_loop();
            }
            let settled = shared.settle(&mut controller, view);
            while done.load(Ordering::SeqCst) != current {
                std::hint::spin_loop();
            }
            let granted = shared.reader_is_open();
            let pending = shared.revoked.load(Ordering::SeqCst);
            if granted || !(settled.locked || pending) {
                round.store(NO_MORE_ROUNDS, Ordering::SeqCst);
            }
            assert!(!granted, "cámara concedida en la vuelta {current}");
            assert!(
                settled.locked || pending,
                "revocación perdida en la vuelta {current}"
            );
        }
        round.store(NO_MORE_ROUNDS, Ordering::SeqCst);
    });
}

/// Lo que tiene que ser cierto cuando una acción y una revocación que se
/// cruzaron han terminado y el vigilante ha dado su vuelta.
fn assert_revoked_and_settled(shared: &Shared) {
    assert!(shared.settle_when_free());
    assert!(!store_is_open(shared));
    assert!(!shared.reader_is_open());
    assert!(!shared.revoked.load(Ordering::SeqCst));
}

/// Una acción entera con el lector abierto, que publica la cámara al
/// terminar, se cruza con una revocación. Encuentre el candado libre u
/// ocupado, el almacén acaba cerrado y la cámara retirada, y la vista que
/// volvió con el almacén abierto es anterior a la revocación.
#[test]
fn action_racing_a_revocation_ends_locked_without_camera() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    for round in 0..STORE_ROUNDS {
        if round > 0 {
            unlock(&shared);
            run_action(&shared, action(r#"{"type":"scan_start"}"#)).unwrap();
        }
        assert!(shared.reader_is_open());
        let start = Barrier::new(2);
        std::thread::scope(|scope| {
            let revoker = scope.spawn(|| {
                start.wait();
                shared.enforce_lock()
            });
            start.wait();
            let view = run_action(&shared, action(r#"{"type":"status"}"#)).unwrap();
            let found = revoker.join().unwrap();
            assert_ne!(found, RevokeLock::Recovered);
            if !view.locked && found == RevokeLock::Busy {
                assert!(shared.revoked.load(Ordering::SeqCst), "vuelta {round}");
            }
        });
        assert_revoked_and_settled(&shared);
    }
}

/// Una acción que pregunta se cruza con una revocación en cualquiera de sus
/// dos mitades o entre ambas. El almacén acaba cerrado, la respuesta dice
/// «bloqueado» y nada de lo que la persona hubiera elegido se aplica.
#[test]
fn asking_action_racing_a_revocation_ends_locked() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    for round in 0..STORE_ROUNDS {
        if round > 0 {
            unlock(&shared);
        }
        let dialog = CountedDialog::default();
        let start = Barrier::new(2);
        std::thread::scope(|scope| {
            let revoker = scope.spawn(|| {
                start.wait();
                shared.enforce_lock()
            });
            start.wait();
            let view = run_with(&shared, import(), &dialog).unwrap();
            revoker.join().unwrap();
            if view.locked {
                assert_eq!(view.error_code, Some("UI_LOCKED"), "vuelta {round}");
            }
        });
        assert!(dialog.opened.load(Ordering::SeqCst) <= 1);
        assert_revoked_and_settled(&shared);
    }
}

/// Dos revocaciones seguidas mientras una acción tiene el controlador: la
/// segunda no borra la marca de la primera ni al revés.
#[test]
fn revocations_in_a_row_leave_one_pending_mark() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let busy = shared.controller.lock().unwrap();
    std::thread::scope(|scope| {
        let first = scope.spawn(|| shared.enforce_lock());
        let second = scope.spawn(|| shared.enforce_lock());
        assert_eq!(first.join().unwrap(), RevokeLock::Busy);
        assert_eq!(second.join().unwrap(), RevokeLock::Busy);
    });
    assert!(shared.revoked.load(Ordering::SeqCst));
    drop(busy);
    assert_revoked_and_settled(&shared);
}

/// Una revocación que encontró el candado libre deja su marca puesta, y
/// volver a abrir el almacén no la arrastra: la acción la recoge antes de
/// empezar, cuando no hay nada que cerrar.
#[test]
fn mark_of_a_revocation_already_applied_does_not_close_the_next_session() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    assert_eq!(shared.enforce_lock(), RevokeLock::Locked);
    assert!(shared.revoked.load(Ordering::SeqCst));
    unlock(&shared);
    assert!(!shared.revoked.load(Ordering::SeqCst));
    assert!(store_is_open(&shared));
    assert!(!shared.settle_when_free());
}
