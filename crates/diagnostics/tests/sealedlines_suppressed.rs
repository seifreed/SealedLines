//! Lo que el límite de ráfaga descarta se cuenta evento a evento, en la
//! cuenta del registro que lo descartó y en ninguna otra.

use sealedlines_diagnostics::testing::{Health, TestClock, capture_monitored};
use sealedlines_diagnostics::{Config, Format};
use tracing::level_filters::LevelFilter;

#[test]
fn every_discarded_event_is_counted_once_by_the_registry_that_discarded_it() {
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Json,
        burst: 5,
        ..Config::default()
    };
    let storm = |events: usize| {
        capture_monitored(&config, &TestClock::default(), |monitor| {
            assert!(monitor.health().is_complete());
            for _ in 0..events {
                tracing::warn!(event_name = "storm.counted", "repetido");
            }
            monitor.health()
        })
    };
    let (health, lines) = storm(12);
    assert_eq!(lines.lines().count(), 6, "cinco eventos y el aviso");
    let lost = |suppressed| Health {
        write_failures: 0,
        suppressed,
        dropped_lines: 0,
        capped_lines: 0,
    };
    assert_eq!(health, lost(7));
    // Otro registro del mismo proceso empieza su cuenta de cero.
    let (health, _) = storm(6);
    assert_eq!(health, lost(1));
}
