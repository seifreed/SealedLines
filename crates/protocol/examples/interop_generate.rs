//! Solo material ficticio, claves efímeras que no se escriben en disco.
use sealedlines_protocol::{FrozenLine, SourceCase, ViewerCase, verify_initial};
use std::time::Instant;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args_os()
        .nth(1)
        .ok_or("Falta directorio temporal de prueba")?;
    let directory = std::path::PathBuf::from(directory);
    let mut source = SourceCase::new(
        vec![
            FrozenLine {
                alias: "A".into(),
                text: "PRIVADO_INTEROP_01".into(),
            },
            FrozenLine {
                alias: "A".into(),
                text: "Contexto sintético interop".into(),
            },
            FrozenLine {
                alias: "B".into(),
                text: "Mensaje sintético interop".into(),
            },
        ],
        "Destinatario ficticio de ensayo".into(),
    )?;
    let initial = source
        .decide_at(
            source.preview_initial_at(&[3], Instant::now())?,
            true,
            false,
            Instant::now(),
        )?
        .ok_or("Entrega ausente")?;
    let mut viewer = ViewerCase::open(verify_initial(&initial)?)?;
    let request = viewer.make_request(2)?;
    let grant = source
        .decide_at(
            source.preview_request_at(&request, Instant::now())?,
            true,
            false,
            Instant::now(),
        )?
        .ok_or("Ampliación ausente")?;
    viewer.incorporate(&grant)?;
    std::fs::write(directory.join("initial.slines"), initial)?;
    std::fs::write(directory.join("request.slines"), request)?;
    std::fs::write(directory.join("grant.slines"), grant)?;
    Ok(())
}
