//! Solo material ficticio, claves efímeras que no se escriben en disco.
use sealedlines_protocol::test_support::TestEntropy;
use sealedlines_protocol::{
    Decision, FrozenLine, ViewerCase,
    test_support::{SystemTimed as _, issue_v1},
    verify_initial,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args_os()
        .nth(1)
        .ok_or("Falta directorio temporal de prueba")?;
    let directory = std::path::PathBuf::from(directory);
    let mut source = issue_v1(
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
        .decide_now(
            source.preview_initial_now(&[3])?,
            Decision::Approve { confirm_all: false },
        )?
        .ok_or("Entrega ausente")?;
    let mut viewer = ViewerCase::open(verify_initial(&initial)?);
    let request = viewer.make_request(2, &mut TestEntropy)?;
    let grant = source
        .decide_now(
            source.preview_request_now(&request)?,
            Decision::Approve { confirm_all: false },
        )?
        .ok_or("Ampliación ausente")?;
    viewer.incorporate(&grant)?;
    std::fs::write(directory.join("initial.slines"), initial)?;
    std::fs::write(directory.join("request.slines"), request)?;
    std::fs::write(directory.join("grant.slines"), grant)?;
    Ok(())
}
