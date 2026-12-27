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

/// Contenido firmado de la entrega de un sobre, sin comprobar su firma, y
/// sus revelaciones ya descodificadas, en el orden en que viajan.
fn delivery_of(envelope: &Value) -> (Value, Vec<Value>) {
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery: Value = serde_json::from_slice(&payload).unwrap();
    let presentation = delivery["presentation"].as_str().unwrap().to_owned();
    let disclosures = presentation
        .split('~')
        .skip(1)
        .filter(|part| !part.is_empty())
        .map(|part| serde_json::from_slice(&decode(part, DELIVERY_LIMIT).ok().unwrap()).unwrap())
        .collect();
    (delivery, disclosures)
}

/// La copia alterada es el mismo sobre, con la misma cabecera y la misma
/// firma, y la misma entrega campo a campo: solo cambia el texto de cada
/// revelación, que lleva un signo más. Vale para una entrega inicial y para
/// una ampliación, de las dos versiones del formato.
#[test]
fn altered_copy_is_the_same_envelope_with_only_the_disclosed_texts_changed() {
    let initial_v2 = include_bytes!("../../../../../examples/interop-v2/01-inicial.slines");
    let grant_v2 = include_bytes!("../../../../../examples/interop-v2/03-ampliacion.slines");
    for example in [INITIAL, GRANT, initial_v2.as_slice(), grant_v2.as_slice()] {
        let original: Value = serde_json::from_slice(example).unwrap();
        let altered: Value = serde_json::from_slice(&altered_copy(example).unwrap()).unwrap();
        let mut same_but_the_delivery = altered.clone();
        same_but_the_delivery["delivery"] = original["delivery"].clone();
        assert_eq!(same_but_the_delivery, original);
        let segments = |envelope: &Value| -> Vec<String> {
            let delivery = envelope["delivery"].as_str().unwrap();
            delivery.split('.').map(str::to_owned).collect()
        };
        let (before, after) = (segments(&original), segments(&altered));
        assert_eq!(after.len(), 3);
        assert_eq!((&after[0], &after[2]), (&before[0], &before[2]));
        let ((delivery, disclosed), (changed, altered)) =
            (delivery_of(&original), delivery_of(&altered));
        let mut same_but_the_presentation = changed.clone();
        same_but_the_presentation["presentation"] = delivery["presentation"].clone();
        assert_eq!(same_but_the_presentation, delivery);
        let receipt = |delivery: &Value| {
            let presentation = delivery["presentation"].as_str().unwrap();
            presentation.split('~').next().unwrap().to_owned()
        };
        assert_eq!(receipt(&changed), receipt(&delivery));
        assert!(changed["presentation"].as_str().unwrap().ends_with('~'));
        assert!(!disclosed.is_empty());
        let expected: Vec<Value> = disclosed
            .iter()
            .map(|disclosure| {
                let mut expected = disclosure.clone();
                let text = disclosure[2]["text"].as_str().unwrap();
                expected[2]["text"] = format!("{text}!").into();
                expected
            })
            .collect();
        assert_eq!(altered, expected);
    }
}
