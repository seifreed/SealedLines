//! Lo que el límite de ráfaga descarta se cuenta evento a evento. Va en su
//! propio binario porque el contador es del proceso y aquí nadie más emite.

use sealedlines_diagnostics::testing::{capture_lines, health};
use sealedlines_diagnostics::{Config, Format};
use tracing::level_filters::LevelFilter;

#[test]
fn every_discarded_event_is_counted_once() {
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Json,
        burst: 5,
        ..Config::default()
    };
    assert_eq!(health().suppressed, 0);
    let ((), lines) = capture_lines(&config, || {
        for _ in 0..12 {
            tracing::warn!(event_name = "storm.counted", "repetido");
        }
    });
    assert_eq!(lines.lines().count(), 6, "cinco eventos y el aviso");
    assert_eq!(health().suppressed, 7);
    assert!(!health().is_complete());
}
