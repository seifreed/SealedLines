//! Medición reproducible de datos ficticios en memoria, sin ventana ni escritura.
use sealedlines_protocol::{
    Decision, FrozenLine, SourceCase,
    test_support::SystemTimed as _,
    transcript::{INPUT_LIMIT, ImportSession},
    verify_initial,
};
use std::{io::Write, time::Instant};

type Outcome = Result<(), Box<dyn std::error::Error>>;
/// Mediana y máximo, en milisegundos, de diez ejecuciones.
fn measure(
    mut operation: impl FnMut() -> Outcome,
) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let mut samples = Vec::new();
    for _ in 0..10 {
        let start = Instant::now();
        operation()?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let [.., lower, upper, _, _, _, max] = samples.as_slice() else {
        return Err("Faltan muestras".into());
    };
    Ok(((lower + upper) / 2.0, *max))
}
fn main() -> Outcome {
    let mut output = std::io::stdout();
    let mut line = "21/12/26, 9:15 - A: ".to_string();
    line.push_str(&"x".repeat(255 - line.len()));
    line.push('\n');
    assert_eq!(line.len(), 256);
    let transcript = line.repeat(INPUT_LIMIT / 256);
    assert_eq!(transcript.len(), INPUT_LIMIT);
    let (median, max) = measure(|| {
        let session = ImportSession::parse(transcript.as_bytes())?;
        assert_eq!(session.records().len(), 40960);
        Ok(())
    })?;
    writeln!(
        output,
        "parser_10mib_40960_registros: mediana_ms={median:.2}, maximo_ms={max:.2}, muestras=10"
    )?;
    let mut source = SourceCase::new(
        (1..=256)
            .map(|p| FrozenLine {
                alias: "A".into(),
                text: format!("Mensaje ficticio {p}"),
            })
            .collect(),
        "Medición sintética".into(),
    )?;
    let initial = source
        .decide_now(
            source.preview_initial_now(&(1..=256).collect::<Vec<_>>())?,
            Decision::Approve { confirm_all: true },
        )?
        .ok_or("Falta entrega")?;
    let (median, max) = measure(|| {
        assert_eq!(verify_initial(&initial)?.positions().len(), 256);
        Ok(())
    })?;
    writeln!(
        output,
        "verificador_256_posiciones: mediana_ms={median:.2}, maximo_ms={max:.2}, muestras=10"
    )?;
    Ok(())
}
