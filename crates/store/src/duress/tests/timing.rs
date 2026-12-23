//! Medición manual del canal de tiempo del desbloqueo. No comprueba nada: por eso no se ejecuta
//! con las demás.
use super::*;
use std::time::Instant;

/// Medición, no comprobación: tiempos de los tres desenlaces de un desbloqueo.
/// `cargo test --release -p sealedlines-store --lib measure_unlock -- --ignored --nocapture`
#[test]
#[ignore = "medición manual del canal de tiempo"]
fn measure_unlock_timings_for_real_wrong_and_duress_phrases() {
    let _serial = TEST_LOCK.lock();
    let median = |mut samples: Vec<u128>| {
        samples.sort();
        samples[samples.len() / 2]
    };
    let (mut real, mut wrong, mut duress) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..7 {
        let temp = private_temp();
        let root = temp.path();
        let (store, _) = populated(root);
        configure(&store, &secret(REAL), &secret(DURESS), &secret(DURESS)).unwrap();
        let start = Instant::now();
        unlock(root, Mode::Source, phrase(REAL)).unwrap().lock();
        real.push(start.elapsed().as_millis());
        let start = Instant::now();
        assert!(unlock(root, Mode::Source, phrase(WRONG)).is_err());
        wrong.push(start.elapsed().as_millis());
        let start = Instant::now();
        unlock(root, Mode::Source, phrase(DURESS)).unwrap().lock();
        duress.push(start.elapsed().as_millis());
    }
    eprintln!(
        "mediana en ms: frase real {}, incorrecta {}, coacción {}",
        median(real),
        median(wrong),
        median(duress)
    );
}
