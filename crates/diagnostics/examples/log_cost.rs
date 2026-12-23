//! Coste del registro: evento descartado por nivel, evento escrito y operación completa.
//! `cargo run --release -p sealedlines-diagnostics --example log_cost`

use std::io::{self, Write};
use std::time::Instant;

use sealedlines_diagnostics::{Config, DiagnosticsLayer, Format, Sink};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;

const EVENTS: u32 = 200_000;
/// Nanosegundos de un segundo.
const NANOS_PER_SECOND: f64 = 1e9;

fn run(level: LevelFilter, body: impl Fn()) -> f64 {
    let config = Config {
        level,
        format: Format::Json,
        burst: u32::MAX,
        ..Config::default()
    };
    let sink = Sink::new(Format::Json, |line| {
        std::hint::black_box(line);
        Ok(())
    });
    let subscriber = tracing_subscriber::registry()
        .with(level)
        .with(DiagnosticsLayer::new(vec![sink], &config));
    tracing::subscriber::with_default(subscriber, || {
        let start = Instant::now();
        for _ in 0..EVENTS {
            body();
        }
        start.elapsed().as_secs_f64() * NANOS_PER_SECOND / f64::from(EVENTS)
    })
}

fn main() -> io::Result<()> {
    let event = || {
        tracing::debug!(target: "sealedlines::measure",
            event_name = "vault.save",
            revision = 7_u64,
            bytes = 2048_u64,
            "Guardado"
        )
    };
    let operation = || {
        let span = tracing::info_span!(target: "sealedlines::measure",
            "operation",
            operation = "commit",
            correlation_id = "0123456789abcdef0123456789abcdef"
        );
        let _entered = span.enter();
        tracing::info!(target: "sealedlines::measure",
            event_name = "delivery.written",
            bytes = 2048_u64,
            "Entrega escrita"
        );
    };
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "evento_descartado_por_nivel: {:.0} ns",
        run(LevelFilter::INFO, event)
    )?;
    writeln!(
        out,
        "evento_escrito_json: {:.0} ns",
        run(LevelFilter::TRACE, event)
    )?;
    writeln!(
        out,
        "operacion_con_evento_y_cierre: {:.0} ns",
        run(LevelFilter::TRACE, operation)
    )
}
