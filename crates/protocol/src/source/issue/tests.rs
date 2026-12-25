//! Fallos propios de la emisión que ninguna entrada alcanza: el tramo ya pasó
//! el límite de mensajes antes de buscarle cubo y la clave de firma es la
//! recién generada. Se comprueban directamente: si algo de eso cambiara,
//! seguirían siendo un error con nombre y no un pánico.
use super::*;
use affinidi_sd_jwt::{JwtSigner, error::SdJwtError};
use sealedlines_diagnostics::testing::{capture, named};

/// Identificador de emisor con la forma del formato, sin azar.
const ISSUER_ID: &str = "00000000-0000-4000-8000-000000000001";

/// Firmante cuya clave no es ninguna clave.
fn broken_signer() -> Signer {
    Signer {
        key: EncodingKey::from_ec_der(&[1, 2, 3]),
    }
}

/// El intento falla con un único error interno de ese paso.
fn assert_issuance_failed<T>(attempt: impl FnOnce() -> Result<T, Error>, step: &str) {
    let (result, events) = capture(|| attempt().map(|_| ()));
    assert_eq!(result, Err(Error::Internal), "{step}");
    let failed = named(&events, "issuance.failed");
    assert_eq!(failed.len(), 1, "{step}");
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(failed[0]["step"], step);
    assert_eq!(failed[0]["error_code"], "PROTO_INTERNAL");
}

#[test]
fn span_larger_than_the_largest_bucket_has_no_place_in_a_receipt() {
    let largest = BUCKETS.into_iter().max().unwrap();
    assert!(Placement::padded(largest, 0).is_ok());
    assert_issuance_failed(|| Placement::padded(largest + 1, 0), "bucket");
}

#[test]
fn receipt_that_cannot_be_signed_is_an_internal_failure() {
    let lines = [FrozenLine {
        alias: "A".into(),
        text: "Texto ficticio".into(),
    }];
    let placement = Placement::padded(1, 0).unwrap();
    assert_issuance_failed(
        || sign_receipt(&lines, &placement, ISSUER_ID, &broken_signer()),
        "sd_jwt_issue",
    );
}

/// El fallo de la biblioteca de firma puede llevar texto ajeno: a la de
/// SD-JWT solo le llega el código estable del error.
#[test]
fn signing_failure_is_reported_as_its_stable_code_only() {
    let refused = broken_signer()
        .sign_jwt(&json!({"typ": RECEIPT_TYPE}), &json!({}))
        .unwrap_err();
    // Se mira lo que este crate pone en el error, no cómo lo escribe la
    // biblioteca: su texto puede cambiar de una versión a otra.
    assert!(
        matches!(&refused, SdJwtError::Signing(detail) if detail == Error::Internal.code()),
        "{refused:?}"
    );
}
