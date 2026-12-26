//! El reloj del sistema y el cronómetro del diagnóstico.
use crate::{SystemClock, clock::Stopwatch};
use sealedlines_app::ports::Clock as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// La hora de pared es la del sistema, contada desde la época.
#[test]
fn wall_clock_is_the_system_time_since_the_epoch() {
    let before = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let read = SystemClock.wall();
    let after = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    assert!(
        before <= read && read <= after,
        "{before:?} {read:?} {after:?}"
    );
    assert!(read > Duration::from_secs(1_700_000_000));
}

/// El cronómetro cuenta lo que pasa desde que se pone en marcha.
#[test]
fn stopwatch_counts_the_milliseconds_that_pass() {
    let stopwatch = Stopwatch::start();
    std::thread::sleep(Duration::from_millis(30));
    let elapsed = stopwatch.elapsed_ms();
    assert!((30..30_000).contains(&elapsed), "{elapsed}");
}
