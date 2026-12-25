//! Defensa en profundidad de la restauración del emisor. El esquema del
//! recibo y la estructura de la emisión ya rechazan estas formas antes de
//! llegar aquí, así que se comprueban directamente: si el esquema se
//! relajara, la restauración las seguiría rechazando.
use super::*;
use crate::test_support::issue_v1;
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use sealedlines_diagnostics::testing::{capture, named};
use serde_json::json;

/// La comprobación falla con un único evento de integridad de ese paso.
fn assert_step_failed<T>(check: impl FnOnce() -> Result<T, Error>, step: &str) {
    let (result, events) = capture(|| check().map(|_| ()));
    assert_eq!(result, Err(Error::Profile), "{step}");
    let failed = named(&events, "case.restore_failed");
    assert_eq!(failed.len(), 1, "{step}");
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(failed[0]["step"], step);
    assert_eq!(failed[0]["error_code"], "PROTO_PROFILE");
}

/// Emisión sintética de tres mensajes.
fn issued() -> SourceCase {
    let lines = (1..=3)
        .map(|position| FrozenLine {
            alias: "A".into(),
            text: format!("MARCADOR_SINTETICO_{position:03}"),
        })
        .collect();
    issue_v1(lines, "Destino de prueba".into()).unwrap()
}

#[test]
fn receipt_that_does_not_declare_its_positions_or_its_version_is_rejected() {
    assert_step_failed(|| declared_shape(&json!({"v": 1})), "receipt_count");
    assert_step_failed(|| declared_shape(&json!({"n": 3})), "receipt_version");
    // Una versión que no cabe en un byte no es ninguna versión.
    assert_step_failed(
        || declared_shape(&json!({"n": 3, "v": 256})),
        "receipt_version",
    );
    assert_eq!(declared_shape(&json!({"n": 3, "v": 1})), Ok((3, 1)));
}

/// Cada posición del tramo tiene su revelación y esa revelación lleva un
/// mensaje: ni una posición que el recibo no revela, ni un valor que no es
/// un mensaje.
#[test]
fn position_without_a_disclosed_message_is_rejected() {
    let source = issued();
    let texts: Vec<_> = restore_lines(&source.full, &[2, 3])
        .unwrap()
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert_eq!(texts, ["MARCADOR_SINTETICO_002", "MARCADOR_SINTETICO_003"]);
    assert_step_failed(|| restore_lines(&source.full, &[4]), "disclosures");
    let content = json!(["AAAAAAAAAAAAAAAAAAAAAA", "m001", {"alias": "A"}]);
    let disclosure = BASE64_URL_SAFE_NO_PAD.encode(content.to_string());
    let text = format!("{}~{disclosure}~", source.full.jws);
    let full = SdJwt::parse(&text, &Sha256Hasher).unwrap();
    assert_step_failed(|| restore_lines(&full, &[1]), "disclosures");
}
