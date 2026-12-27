//! Lo que un sobre declara sin que nadie compruebe aún su firma, y la copia
//! alterada de ensayo: el mismo sobre con una sola cosa cambiada.
use super::*;
use crate::Operation;

const REQUEST: &[u8] = include_bytes!("../../../../../examples/interop/02-pedir-contexto.slines");
const GRANT: &[u8] = include_bytes!("../../../../../examples/interop/03-ampliacion.slines");
const RECEIPT: &str = "456Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ";
const REQUESTED: &str = "f40a6e40-872a-402e-9d51-eaa0ea3f5076";

/// Una petición lo lleva escrito en el sobre; una entrega, en su contenido
/// firmado.
#[test]
fn envelope_declares_its_receipt_its_request_and_its_positions() {
    let declared = |bytes: &[u8]| Envelope::read(bytes).unwrap().declared().unwrap();
    assert_eq!(
        declared(REQUEST),
        Declared {
            receipt_id: RECEIPT.into(),
            request_id: Some(REQUESTED.into()),
            positions: vec![2],
        }
    );
    assert_eq!(
        declared(INITIAL),
        Declared {
            receipt_id: RECEIPT.into(),
            request_id: None,
            positions: vec![3],
        }
    );
    assert_eq!(
        declared(GRANT),
        Declared {
            receipt_id: RECEIPT.into(),
            request_id: Some(REQUESTED.into()),
            positions: vec![2],
        }
    );
}

/// Solo el sobre de una petición pide una posición: el de una entrega no se
/// toma por una, aunque la ampliación responda a esa misma petición.
#[test]
fn only_the_envelope_of_a_request_asks_for_a_position() {
    let request = |bytes: &[u8]| Envelope::read(bytes).unwrap().request().cloned();
    assert_eq!(
        request(REQUEST),
        Some(Requested {
            receipt_id: RECEIPT.into(),
            request_id: REQUESTED.into(),
            position: 2,
        })
    );
    assert_eq!(request(INITIAL), None);
    assert_eq!(request(GRANT), None);
    let slot = |bytes: &[u8]| Envelope::read(bytes).unwrap().slot();
    assert_eq!(slot(REQUEST), Some(2));
    assert_eq!(slot(INITIAL), None);
    assert_eq!(slot(GRANT), None);
}

/// Un sobre es de la operación que declara, y de ninguna otra.
#[test]
fn envelope_is_of_the_operation_it_declares() {
    let kind = |bytes: &[u8]| Envelope::read(bytes).unwrap().kind();
    assert_eq!(kind(INITIAL), Operation::Initial);
    assert_eq!(kind(REQUEST), Operation::Request);
    assert_eq!(kind(GRANT), Operation::Grant);
}

/// El límite propio de una petición es del sobre: otro documento que diga
/// ser una petición se rechaza por su forma, no por ese tamaño.
#[test]
fn request_size_limit_applies_only_to_envelopes() {
    let long = format!(
        r#"{{"v":1,"kind":"request","presentation":"{}"}}"#,
        "a".repeat(REQUEST_LIMIT)
    );
    assert!(long.len() > REQUEST_LIMIT && long.len() <= DELIVERY_LIMIT);
    assert_eq!(
        read_document(Document::Envelope, long.as_bytes()).err(),
        Some(Error::Limit)
    );
    let (result, events) = capture(|| read_document(Document::Delivery, long.as_bytes()));
    assert_eq!(result.err(), Some(Error::Format));
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["reason"], "schema");
    assert!(rejected[0].get("limit").is_none());
}

/// Texto de la primera revelación de la entrega de un sobre.
fn first_disclosed_text(envelope: &Value) -> String {
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery: Value = serde_json::from_slice(&payload).unwrap();
    let presentation = delivery["presentation"].as_str().unwrap();
    let first = presentation.split('~').nth(1).unwrap();
    let bytes = decode(first, DELIVERY_LIMIT).ok().unwrap();
    let disclosure: Value = serde_json::from_slice(&bytes).unwrap();
    disclosure[2]["text"].as_str().unwrap().to_owned()
}

/// La copia alterada es el mismo sobre, con la misma cabecera y la misma
/// firma: solo cambia el texto de la primera revelación.
#[test]
fn altered_copy_is_the_same_envelope_with_only_the_disclosed_text_changed() {
    let original: Value = serde_json::from_slice(INITIAL).unwrap();
    let altered: Value = serde_json::from_slice(&altered_copy(INITIAL).unwrap()).unwrap();
    for field in ["v", "kind", "key"] {
        assert_eq!(altered[field], original[field], "{field}");
    }
    let parts = |envelope: &Value| -> Vec<String> {
        let delivery = envelope["delivery"].as_str().unwrap();
        delivery.split('.').map(str::to_owned).collect()
    };
    let (before, after) = (parts(&original), parts(&altered));
    assert_eq!(after[0], before[0]);
    assert_ne!(after[1], before[1]);
    assert_eq!(after[2], before[2]);
    assert_eq!(
        first_disclosed_text(&altered),
        format!("{}!", first_disclosed_text(&original))
    );
}
