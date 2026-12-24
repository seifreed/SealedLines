//! Formato v2. Solo material ficticio, claves efímeras que no se escriben en disco.
use sealedlines_protocol::test_support::TestEntropy;
use sealedlines_protocol::{
    Decision, Error, FrozenLine, SourceCase, ViewerCase,
    test_support::{ReceiptLayout as _, SystemTimed as _},
    verify_initial,
};
/// Tramo ficticio: el primer mensaje nunca se divulga.
fn conversation() -> Vec<FrozenLine> {
    vec![
        FrozenLine {
            alias: "A".into(),
            text: "PRIVADO_INTEROP_01".into(),
        },
        FrozenLine {
            alias: "A".into(),
            text: "Voy a denunciar el vertido.".into(),
        },
        FrozenLine {
            alias: "B".into(),
            text: "Si haces eso, no vuelvas mañana.".into(),
        },
    ]
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args_os()
        .nth(1)
        .ok_or("Falta directorio temporal de prueba")?;
    let directory = std::path::PathBuf::from(directory);
    let mut source = SourceCase::new_v2(
        conversation(),
        "Destinatario ficticio de ensayo".into(),
        &mut TestEntropy,
    )?;
    // Las posiciones son las del recibo: el tramo empieza en un punto aleatorio.
    let first = source.first_position();
    let total = source.receipt_positions();
    let filler = if first > 1 { 1 } else { total };
    let initial = source
        .decide_now(
            source.preview_initial_now(&[first + 2])?,
            Decision::Approve { confirm_all: false },
        )?
        .ok_or("Entrega ausente")?;
    let mut viewer = ViewerCase::open(verify_initial(&initial)?);
    let request = viewer.make_request(first + 1, &mut TestEntropy)?;
    let grant = source
        .decide_now(
            source.preview_request_now(&request)?,
            Decision::Approve { confirm_all: false },
        )?
        .ok_or("Ampliación ausente")?;
    viewer.incorporate(&grant)?;
    // El visor puede pedir una posición de relleno; la fuente no puede concederla.
    let padding = viewer.make_request(filler, &mut TestEntropy)?;
    if !matches!(source.preview_request_now(&padding), Err(Error::Filler)) {
        return Err("La petición sobre relleno debe descartarse".into());
    }
    let expected = serde_json::json!({
        "format": 2,
        "receiptId": source.receipt_id(),
        "positions": total,
        "firstVisible": [first + 2],
        "afterGrantVisible": [first + 1, first + 2],
        "neverDisclosed": [first],
        "fillerRequested": filler,
        "declineProducesFile": false,
        "privateKeyIncluded": false
    });
    std::fs::write(directory.join("01-inicial.slines"), initial)?;
    std::fs::write(directory.join("02-pedir-contexto.slines"), request)?;
    std::fs::write(directory.join("03-ampliacion.slines"), grant)?;
    std::fs::write(directory.join("04-pedir-relleno.slines"), padding)?;
    std::fs::write(
        directory.join("esperado.json"),
        serde_json::to_string_pretty(&expected)? + "\n",
    )?;
    Ok(())
}
