//! Carreras entre un dueño del controlador y una revocación, con hilos de
//! verdad. Cada prueba suelta los dos a la vez, muchas veces, y comprueba lo
//! que tiene que ser cierto cuando ambos han terminado, sea cual sea el
//! orden en que se cruzaron: la cámara no queda concedida, y la revocación
//! que encontró el controlador tomado la aplicó quien lo tenía (auditoría
//! 10, B3, y auditoría 11, B1). Los cruces, uno a uno y sin azar, están en
//! `crossings.rs`; aquí se ejercita lo que ordena la puerta, que ningún
//! punto de pausa puede partir.
use super::first_half::{CountedDialog, import};
use super::*;
use crate::test_support::scratch;
use std::sync::Barrier;

/// Cruces de la carrera que no abre ningún almacén: los suficientes para
/// que una ventana de nanosegundos se dé muchas veces.
const TIGHT_ROUNDS: usize = 200_000;
/// Desfases distintos, en vueltas de espera activa, con los que el dueño
/// suelta el controlador respecto de la revocación: barren el cruce.
const STAGGERS: usize = 64;
/// Cruces de las que abren un almacén en cada vuelta, que derivan su clave.
const STORE_ROUNDS: usize = 8;
/// Señal de que no quedan más vueltas.
const NO_MORE_ROUNDS: usize = usize::MAX;

/// Lo que comparten los dos hilos de la carrera apretada.
#[derive(Default)]
struct Round {
    /// Vuelta en curso; la abre el dueño con el controlador ya tomado.
    current: AtomicUsize,
    /// Vuelta en la que la revocación ya ha salido.
    started: AtomicUsize,
    /// Vuelta cuya revocación ha terminado.
    done: AtomicUsize,
    /// Veces que la revocación encontró el controlador tomado.
    busy: AtomicUsize,
    /// La última lo encontró tomado.
    last_was_busy: AtomicBool,
}

/// Hilo que revoca una vez por vuelta: espera, sin dormirse, a que cambie,
/// avisa de que sale, revoca y anota cómo encontró el controlador.
fn revoke_each_round(shared: &Shared, round: &Round) {
    let mut attended = 0;
    loop {
        let current = round.current.load(Ordering::SeqCst);
        if current == NO_MORE_ROUNDS {
            return;
        }
        if current == attended {
            std::hint::spin_loop();
            continue;
        }
        attended = current;
        round.started.store(attended, Ordering::SeqCst);
        let busy = shared.enforce_lock() == RevokeLock::Busy;
        round.last_was_busy.store(busy, Ordering::SeqCst);
        round.busy.fetch_add(usize::from(busy), Ordering::SeqCst);
        round.done.store(attended, Ordering::SeqCst);
    }
}

/// Espera, sin dormirse, a que `counter` llegue a `value`.
fn spin_until(counter: &AtomicUsize, value: usize) {
    while counter.load(Ordering::SeqCst) != value {
        std::hint::spin_loop();
    }
}

/// Auditoría 10, B3, y auditoría 11, B1. Un dueño suelta el controlador con
/// la vista del lector, que concede la cámara, mientras llega una
/// revocación. Terminadas las dos, la cámara no está concedida, y si la
/// revocación encontró el controlador tomado, el dueño salió con el almacén
/// cerrado: no hay revocación que encuentre a alguien y se quede sin
/// aplicar.
///
/// Los dos hilos esperan sin dormirse y el dueño suelta con un desfase que
/// cambia en cada vuelta, para que su salida y la revocación se crucen de
/// todas las maneras: unas veces lo encuentra tomado y otras libre.
#[test]
fn release_racing_a_revocation_never_loses_it_nor_leaves_the_camera_granted() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let reader = shared.controller.lock().unwrap().view();
    assert!(reader_open(&reader));
    let round = Round::default();
    std::thread::scope(|scope| {
        scope.spawn(|| revoke_each_round(&shared, &round));
        for current in 1..=TIGHT_ROUNDS {
            let seen = shared.revocations();
            let hold = Hold::over(&shared, shared.controller.lock().unwrap(), seen);
            round.current.store(current, Ordering::SeqCst);
            spin_until(&round.started, current);
            for _ in 0..current % STAGGERS {
                std::hint::spin_loop();
            }
            let settled = hold.release(reader.clone());
            spin_until(&round.done, current);
            let granted = shared.reader_is_open();
            let lost = round.last_was_busy.load(Ordering::SeqCst) && !settled.locked;
            if granted || lost {
                round.current.store(NO_MORE_ROUNDS, Ordering::SeqCst);
            }
            assert!(!granted, "cámara concedida en la vuelta {current}");
            assert!(!lost, "revocación perdida en la vuelta {current}");
        }
        round.current.store(NO_MORE_ROUNDS, Ordering::SeqCst);
    });
    let busy = round.busy.load(Ordering::SeqCst);
    assert!(
        busy > 0,
        "ninguna revocación encontró el controlador tomado"
    );
}

/// Lo que tiene que ser cierto cuando una acción que no abre nada y una
/// revocación que se cruzaron han terminado, sin esperar a nadie más.
fn assert_revoked(shared: &Shared) {
    assert!(!store_is_open(shared));
    assert!(!shared.reader_is_open());
    assert!(shared.settle_when_free());
}

/// Una acción entera con el lector abierto, que publica la cámara al
/// terminar, se cruza con una revocación. Encuentre el candado libre u
/// ocupado, el almacén acaba cerrado y la cámara retirada; y si lo encontró
/// ocupado, la vista de la acción ya es la del almacén cerrado.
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
            if found == RevokeLock::Busy {
                assert!(view.locked, "vuelta {round}");
            }
        });
        assert_revoked(&shared);
    }
}

/// Auditoría 11, B1, con hilos: abrir el almacén se cruza con una
/// revocación. Si encontró el controlador tomado por el desbloqueo, el
/// desbloqueo termina con el almacén cerrado; y en cualquier orden, lo que
/// dice la vista es lo que hay.
#[test]
fn unlock_racing_a_revocation_never_stays_open_behind_it() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let phrase = format!(r#"{{"type":"unlock","phrase":"{PHRASE}","confirmation":null}}"#);
    for round in 0..STORE_ROUNDS {
        run_action(&shared, action(r#"{"type":"lock"}"#)).unwrap();
        let start = Barrier::new(2);
        std::thread::scope(|scope| {
            let revoker = scope.spawn(|| {
                start.wait();
                shared.enforce_lock()
            });
            start.wait();
            let view = run_action(&shared, action(&phrase)).unwrap();
            if revoker.join().unwrap() == RevokeLock::Busy {
                assert!(view.locked, "vuelta {round}");
            }
            assert_eq!(view.locked, !store_is_open(&shared), "vuelta {round}");
        });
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
        assert_revoked(&shared);
    }
}
