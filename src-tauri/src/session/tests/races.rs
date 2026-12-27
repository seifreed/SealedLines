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

/// Cruces de la carrera que no abre ningún almacén: los suficientes para
/// que cada clase de cruce se dé miles de veces (la más rara, `leave`
/// negado, sale en torno a una de cada doce vueltas). Eran 200 000 cuando
/// casi todas las vueltas daban la misma clase; con los dos desfases, los
/// candados se disputan de verdad en cada vuelta y cada una cuesta más.
const TIGHT_ROUNDS: usize = 50_000;
/// Desfases distintos, en vueltas de espera activa, con los que el dueño
/// suelta el controlador y con los que sale la revocación: entre los dos
/// barren el cruce en los dos sentidos.
const STAGGERS: usize = 64;
/// Cruces de las que abren un almacén en cada vuelta, que derivan su clave.
const STORE_ROUNDS: usize = 8;
/// Vueltas de más que se conceden a esas pruebas si a las ocho aún no se
/// han dado las dos clases de cruce.
const MAX_STORE_ROUNDS: usize = 64;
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
    /// La última encontró el controlador tomado.
    last_was_busy: AtomicBool,
}

/// Espera activa de `turns` vueltas: el desfase de un hilo.
fn stagger(turns: usize) {
    for _ in 0..turns {
        std::hint::spin_loop();
    }
}

/// Hilo que revoca una vez por vuelta: espera, sin dormirse, a que cambie,
/// avisa de que sale, deja pasar su desfase, revoca y anota cómo encontró el
/// controlador.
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
        stagger((attended / STAGGERS) % STAGGERS);
        let busy = shared.enforce_lock() == RevokeLock::Busy;
        round.last_was_busy.store(busy, Ordering::SeqCst);
        round.done.store(attended, Ordering::SeqCst);
    }
}

/// Espera, sin dormirse, a que `counter` llegue a `value`.
fn spin_until(counter: &AtomicUsize, value: usize) {
    while counter.load(Ordering::SeqCst) != value {
        std::hint::spin_loop();
    }
}

/// Las tres maneras en que la salida de un dueño se cruza con una
/// revocación, y cuántas vueltas dieron cada una.
#[derive(Debug, Default)]
struct Crossed {
    /// La revocación llegó antes de que el dueño pusiera al día su cuenta:
    /// lo encontró tomado y el dueño la aplicó a la primera (cruce 8).
    before_catching_up: usize,
    /// Llegó entre poner al día y soltar: lo encontró tomado, `leave` se
    /// negó a soltar y el dueño la aplicó en su segundo intento.
    leave_refused: usize,
    /// Llegó con el controlador ya suelto: cerró ella (cruces 11 y 12).
    after_releasing: usize,
}

/// Una vuelta de la carrera apretada: el dueño toma el controlador, deja
/// salir a la revocación y suelta con su desfase. Devuelve la vista con la
/// que salió, si la revocación lo encontró tomado y cuántas veces fue a
/// soltar alguien (`leaves` cuenta las de los dos hilos).
fn tight_round(
    shared: &Shared,
    round: &Round,
    leaves: &AtomicUsize,
    current: usize,
    reader: &View,
) -> (View, bool, usize) {
    let before = leaves.load(Ordering::SeqCst);
    let hold = Hold::waiting(shared, shared.revocations());
    round.current.store(current, Ordering::SeqCst);
    spin_until(&round.started, current);
    stagger(current % STAGGERS);
    let settled = hold.release(reader.clone());
    spin_until(&round.done, current);
    let busy = round.last_was_busy.load(Ordering::SeqCst);
    (settled, busy, leaves.load(Ordering::SeqCst) - before)
}

/// Auditoría 10, B3, y auditoría 11, B1. Un dueño suelta el controlador con
/// la vista del lector, que concede la cámara, mientras llega una
/// revocación. Terminadas las dos, la cámara no está concedida, y si la
/// revocación encontró el controlador tomado, el dueño salió con el almacén
/// cerrado: no hay revocación que encuentre a alguien y se quede sin
/// aplicar.
///
/// Los dos hilos esperan sin dormirse y cada uno sale con un desfase que
/// cambia en cada vuelta, para que la salida del dueño y la revocación se
/// crucen de las tres maneras ([`Crossed`]). La prueba exige que se hayan
/// dado las tres: si alguna no se diera, lo afirmado arriba no se habría
/// comprobado para ella.
#[test]
fn release_racing_a_revocation_never_loses_it_nor_leaves_the_camera_granted() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let reader = shared.controller.unguarded().lock().unwrap().view();
    assert!(reader_open(&reader));
    let leaves = Arc::new(AtomicUsize::new(0));
    let counted = leaves.clone();
    shared.probe.set(move |_, reached| {
        counted.fetch_add(usize::from(reached == Point::Leaving), Ordering::SeqCst);
    });
    let (round, mut crossed) = (Round::default(), Crossed::default());
    std::thread::scope(|scope| {
        scope.spawn(|| revoke_each_round(&shared, &round));
        for current in 1..=TIGHT_ROUNDS {
            let (settled, busy, left) = tight_round(&shared, &round, &leaves, current, &reader);
            let granted = shared.reader_is_open();
            let lost = busy && !settled.locked;
            // Tomado: solo va a soltar el dueño, una vez o dos. Libre: el
            // dueño una vez y la revocación otra.
            let coherent = (1..=2).contains(&left) && (busy || left == 2);
            if granted || lost || !coherent {
                round.current.store(NO_MORE_ROUNDS, Ordering::SeqCst);
            }
            assert!(!granted, "cámara concedida en la vuelta {current}");
            assert!(!lost, "revocación perdida en la vuelta {current}");
            assert!(coherent, "vuelta {current}: tomado {busy}, salidas {left}");
            crossed.before_catching_up += usize::from(busy && left == 1);
            crossed.leave_refused += usize::from(busy && left == 2);
            crossed.after_releasing += usize::from(!busy);
        }
        round.current.store(NO_MORE_ROUNDS, Ordering::SeqCst);
    });
    println!("{crossed:?}");
    assert!(crossed.before_catching_up > 0, "{crossed:?}");
    assert!(crossed.leave_refused > 0, "{crossed:?}");
    assert!(crossed.after_releasing > 0, "{crossed:?}");
}

/// Lo que tiene que ser cierto cuando una acción que no abre nada y una
/// revocación que se cruzaron han terminado, sin esperar a nadie más.
fn assert_revoked(shared: &Shared) {
    assert!(!store_is_open(shared));
    assert!(!shared.reader_is_open());
    assert!(shared.settle_when_free());
}

/// Cuántas vueltas encontró la revocación el controlador tomado y cuántas
/// libre, en una prueba que cruza una acción entera con ella.
#[derive(Debug, Default)]
struct Met {
    busy: usize,
    free: usize,
}
impl Met {
    fn note(&mut self, found: RevokeLock) {
        assert_ne!(found, RevokeLock::Recovered);
        self.busy += usize::from(found == RevokeLock::Busy);
        self.free += usize::from(found == RevokeLock::Locked);
    }
    /// Queda otra vuelta: las ocho de siempre y, si aún falta una de las
    /// dos clases de cruce, las que hagan falta hasta el máximo.
    fn another(&self, round: usize) -> bool {
        let both = self.busy > 0 && self.free > 0;
        round < STORE_ROUNDS || (!both && round < MAX_STORE_ROUNDS)
    }
    /// Se dieron las dos clases: lo afirmado dentro de cada vuelta se
    /// comprobó con el controlador tomado y con el controlador libre.
    fn assert_both(&self) {
        assert!(self.busy > 0 && self.free > 0, "{self:?}");
    }
}

/// Ejecuta `act` cruzada con una revocación que espera en otro hilo, sin
/// dormirse. En las vueltas pares las dos salen a la vez; en las impares la
/// revocación sale cuando la acción ya tiene el controlador, para que lo
/// encuentre tomado. En qué orden se cruzan después no lo decide la prueba.
fn racing<T>(shared: &Shared, round: usize, act: impl FnOnce() -> T) -> (T, RevokeLock) {
    let once_taken = round % 2 == 1;
    let go = Arc::new(AtomicBool::new(false));
    let taken = go.clone();
    shared.probe.set(move |_, reached| {
        if once_taken && reached == Point::Taken {
            taken.store(true, Ordering::SeqCst);
        }
    });
    let waiting = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let revoker = scope.spawn(|| {
            waiting.store(true, Ordering::SeqCst);
            while !go.load(Ordering::SeqCst) {
                std::hint::spin_loop();
            }
            shared.enforce_lock()
        });
        // El hilo que revoca ya está en su espera activa: sale en cuanto
        // se le deja, sin el retraso de arrancar.
        while !waiting.load(Ordering::SeqCst) {
            std::hint::spin_loop();
        }
        if !once_taken {
            go.store(true, Ordering::SeqCst);
        }
        let done = act();
        // Por si la acción no llegó a tomar el controlador.
        go.store(true, Ordering::SeqCst);
        (done, revoker.join().unwrap())
    })
}

/// Una acción entera con el lector abierto, que publica la cámara al
/// terminar, se cruza con una revocación. Encuentre el candado libre u
/// ocupado, el almacén acaba cerrado y la cámara retirada; y si lo encontró
/// ocupado, la vista de la acción ya es la del almacén cerrado.
#[test]
fn action_racing_a_revocation_ends_locked_without_camera() {
    let (_temp, root) = scratch();
    let shared = scanning(&root);
    let mut met = Met::default();
    let mut round = 0;
    while met.another(round) {
        if round > 0 {
            unlock(&shared);
            run_action(&shared, action(r#"{"type":"scan_start"}"#)).unwrap();
        }
        assert!(shared.reader_is_open());
        let status = || run_action(&shared, action(r#"{"type":"status"}"#)).unwrap();
        let (view, found) = racing(&shared, round, status);
        met.note(found);
        if found == RevokeLock::Busy {
            assert!(view.locked, "vuelta {round}");
        }
        assert_revoked(&shared);
        round += 1;
    }
    met.assert_both();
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
    let mut met = Met::default();
    let mut round = 0;
    while met.another(round) {
        run_action(&shared, action(r#"{"type":"lock"}"#)).unwrap();
        let unlock = || run_action(&shared, action(&phrase)).unwrap();
        let (view, found) = racing(&shared, round, unlock);
        met.note(found);
        if found == RevokeLock::Busy {
            assert!(view.locked, "vuelta {round}");
        }
        assert_eq!(view.locked, !store_is_open(&shared), "vuelta {round}");
        round += 1;
    }
    met.assert_both();
}

/// Una acción que pregunta se cruza con una revocación en cualquiera de sus
/// dos mitades o entre ambas. El almacén acaba cerrado; si la revocación
/// encontró el controlador tomado, la respuesta dice «bloqueado», y si la
/// acción no salió bloqueada es que preguntó, una vez, antes de que llegara.
#[test]
fn asking_action_racing_a_revocation_ends_locked() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let mut met = Met::default();
    let mut round = 0;
    while met.another(round) {
        if round > 0 {
            unlock(&shared);
        }
        let dialog = CountedDialog::default();
        let asking = || run_with(&shared, import(), &dialog).unwrap();
        let (view, found) = racing(&shared, round, asking);
        met.note(found);
        let opened = dialog.opened.load(Ordering::SeqCst);
        if found == RevokeLock::Busy {
            assert!(view.locked, "vuelta {round}");
        }
        if view.locked {
            assert_eq!(view.error_code, Some("UI_LOCKED"), "vuelta {round}");
        } else {
            assert_eq!((opened, found), (1, RevokeLock::Locked), "vuelta {round}");
        }
        assert_revoked(&shared);
        round += 1;
    }
    met.assert_both();
}
