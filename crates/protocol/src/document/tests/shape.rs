//! Límites y formas que la lectura comprueba por su cuenta: el JWS compacto,
//! el base64url canónico, la sal de una revelación y la copia alterada de
//! ensayo. Varias quedan detrás de un esquema que ya las rechaza; se
//! comprueban directamente para que sigan valiendo si el esquema cambia.
use super::*;
use crate::limits::{DELIVERY_LIMIT, ENCODED_HEADER_LIMIT};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::json;

/// Firma con la forma de una ES256, a cero.
fn blank_signature() -> String {
    BASE64_URL_SAFE_NO_PAD.encode([0; 64])
}

/// El JWS compacto se rechaza por tamaño con un único evento que dice el límite.
fn assert_compact_over(compact: &str, limit: usize) {
    let (result, events) = capture(|| read_compact(compact).map(|_| ()));
    assert_eq!(result, Err(Error::Limit));
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["kind"], "compact");
    assert_eq!(rejected[0]["limit"], limit);
    assert_eq!(rejected[0]["error_code"], "PROTO_LIMIT");
}

/// En el límite se sigue leyendo, y falla por no tener tres segmentos.
#[test]
fn compact_above_the_delivery_limit_is_a_limit_error_before_reading_it() {
    assert_compact_over(&"a".repeat(DELIVERY_LIMIT + 1), DELIVERY_LIMIT);
    let at_limit = "a".repeat(DELIVERY_LIMIT);
    assert_eq!(read_compact(&at_limit).err(), Some(Error::Format));
}

/// La cabecera tiene su propio límite, medido sobre el texto codificado: en
/// el límite se sigue leyendo y falla por otra cosa; un carácter más, no.
#[test]
fn compact_header_above_its_limit_is_a_limit_error() {
    let with_header = |length: usize| format!("{}.e30.{}", "a".repeat(length), blank_signature());
    assert_compact_over(&with_header(ENCODED_HEADER_LIMIT + 1), ENCODED_HEADER_LIMIT);
    let (result, _) = capture(|| read_compact(&with_header(ENCODED_HEADER_LIMIT)).map(|_| ()));
    assert!(matches!(result, Err(error) if error != Error::Limit));
}

/// La firma de un JWS compacto son 64 bytes en su única forma de
/// escribirse: ni más corta, ni más larga, ni con otro final.
#[test]
fn compact_signature_that_is_not_64_canonical_bytes_is_rejected() {
    let initial: Value = serde_json::from_slice(INITIAL).unwrap();
    let delivery = initial["delivery"].as_str().unwrap();
    let (signed, signature) = delivery.rsplit_once('.').unwrap();
    assert!(read_compact(&format!("{signed}.{}", blank_signature())).is_ok());
    for signature in [
        BASE64_URL_SAFE_NO_PAD.encode([0; 63]),
        not_canonical(signature),
        String::new(),
    ] {
        let compact = format!("{signed}.{signature}");
        let (result, events) = capture(|| read_compact(&compact).map(|_| ()));
        assert_eq!(result, Err(Error::Format), "{signature}");
        let rejected = named(&events, "document.rejected");
        assert_eq!(rejected.len(), 1, "{signature}");
        assert_eq!(rejected[0]["kind"], "compact");
        assert_eq!(rejected[0]["reason"], "base64");
    }
    // Un byte de más ya no cabe en una firma.
    let long = format!("{signed}.{}", BASE64_URL_SAFE_NO_PAD.encode([0; 65]));
    assert_eq!(read_compact(&long).err(), Some(Error::Limit));
}

/// El resumen de cada línea del recibo tampoco tiene más que una forma.
#[test]
fn receipt_digest_that_is_not_canonical_is_rejected() {
    let initial: Value = serde_json::from_slice(INITIAL).unwrap();
    let (_, payload) = read_compact(initial["delivery"].as_str().unwrap()).unwrap();
    let delivery: Value = serde_json::from_slice(&payload).unwrap();
    let signed_receipt = delivery["presentation"].as_str().unwrap();
    let (_, payload) = read_compact(signed_receipt.split('~').next().unwrap()).unwrap();
    let mut receipt: Value = serde_json::from_slice(&payload).unwrap();
    assert!(read_document(Document::Receipt, &payload).is_ok());
    let digest = &mut receipt[crate::format::claim_name(1)]["_sd"][0];
    *digest = not_canonical(digest.as_str().unwrap()).into();
    assert_not_canonical(Document::Receipt, &receipt, "receipt");
}

/// Contenido firmado del recibo del ejemplo, sin comprobar su firma.
fn example_receipt() -> Value {
    let initial: Value = serde_json::from_slice(INITIAL).unwrap();
    let (_, payload) = read_compact(initial["delivery"].as_str().unwrap()).unwrap();
    let delivery: Value = serde_json::from_slice(&payload).unwrap();
    let signed_receipt = delivery["presentation"].as_str().unwrap();
    let (_, payload) = read_compact(signed_receipt.split('~').next().unwrap()).unwrap();
    serde_json::from_slice(&payload).unwrap()
}

/// Error y motivo con los que la regla propia rechaza el recibo del ejemplo
/// tras `edit`.
fn receipt_refusal(edit: impl Fn(&mut Value)) -> (Error, Option<&'static str>) {
    let mut receipt = example_receipt();
    edit(&mut receipt);
    let rejection = receipt::read(&receipt).err().unwrap();
    (rejection.error, rejection.reason)
}

/// El recibo tiene una posición por cada una que declara, ni una más, y cada
/// posición lleva su resumen, distinto del de las demás.
#[test]
fn receipt_whose_positions_are_not_the_declared_ones_each_with_its_digest_is_rejected() {
    assert!(receipt::read(&example_receipt()).is_ok());
    let first = crate::format::claim_name(1);
    let second = crate::format::claim_name(2);
    assert_eq!(
        receipt_refusal(|receipt| receipt["m004"] = receipt["m001"].clone()),
        (Error::Profile, Some("claim_count"))
    );
    assert_eq!(
        receipt_refusal(|receipt| receipt[&first] = json!({})),
        (Error::Profile, Some("digest"))
    );
    assert_eq!(
        receipt_refusal(|receipt| receipt[&second] = receipt[&first].clone()),
        (Error::Profile, Some("digest"))
    );
}

/// Error, límite y motivo de un rechazo de `decode` o de `decode_exact`.
fn refusal<T>(decoded: Result<T, Rejection>) -> (Error, Option<usize>, Option<&'static str>) {
    let rejection = decoded.err().unwrap();
    assert!(!rejection.logged);
    (rejection.error, rejection.limit, rejection.reason)
}

#[test]
fn base64url_is_read_only_in_its_canonical_form_and_within_its_size() {
    assert_eq!(decode("AAAA", 3).ok(), Some(vec![0, 0, 0]));
    assert_eq!(decode_exact::<3>("AAAA").ok(), Some([0, 0, 0]));
    // Más bytes que el límite, sea un máximo o el tamaño exigido.
    assert_eq!(refusal(decode("AAAA", 2)), (Error::Limit, Some(2), None));
    assert_eq!(
        refusal(decode_exact::<2>("AAAA")),
        (Error::Limit, Some(2), None)
    );
    // Otro alfabeto, relleno y bits sobrantes que no son cero.
    for text in ["AA+/", "AA==", "AB"] {
        assert_eq!(
            refusal(decode(text, 8)),
            (Error::Format, None, Some("base64")),
            "{text}"
        );
    }
    // Menos bytes de los exigidos.
    assert_eq!(
        refusal(decode_exact::<4>("AAAA")),
        (Error::Format, None, Some("base64"))
    );
}

/// Revelación sintética con esa sal.
fn disclosure_salted(salt: &str) -> Value {
    json!([salt, "m001", {"alias": "A", "text": "Texto ficticio"}])
}

/// La sal de una revelación son al menos dieciséis bytes en base64url
/// canónico. El esquema ya exige veintidós caracteres; la regla propia lo
/// repite sobre los bytes.
#[test]
fn disclosure_salt_shorter_than_sixteen_bytes_is_a_profile_error() {
    let enough = BASE64_URL_SAFE_NO_PAD.encode([0; 16]);
    assert!(disclosure::read(&disclosure_salted(&enough)).is_ok());
    let short = BASE64_URL_SAFE_NO_PAD.encode([0; 15]);
    let rejection = disclosure::read(&disclosure_salted(&short)).err().unwrap();
    assert_eq!(rejection.error, Error::Profile);
    assert_eq!(rejection.reason, Some("salt"));
}

/// El mensaje de una revelación tiene algo visible y ni un carácter nulo ni
/// un retorno de carro; un salto de línea sí cabe.
#[test]
fn disclosure_text_that_is_blank_or_carries_a_nul_or_a_carriage_return_is_rejected() {
    let salt = BASE64_URL_SAFE_NO_PAD.encode([0; 16]);
    let with_text = |text: &str| json!([salt, "m001", {"alias": "A", "text": text}]);
    assert!(disclosure::read(&with_text("Texto\nficticio")).is_ok());
    for text in [" ", "Texto\0ficticio", "Texto\rficticio"] {
        let rejection = disclosure::read(&with_text(text)).err().unwrap();
        assert_eq!(rejection.error, Error::Profile, "{text:?}");
        assert_eq!(rejection.reason, Some("text"), "{text:?}");
    }
}

/// Veintidós caracteres del alfabeto que no son la forma canónica de ningún
/// valor pasan el esquema y los rechaza la lectura, sin decir el tamaño.
#[test]
fn disclosure_salt_that_is_not_canonical_base64url_is_rejected() {
    let salt = format!("{}B", "A".repeat(21));
    let bytes = serde_json::to_vec(&disclosure_salted(&salt)).unwrap();
    let (result, events) = capture(|| read_document(Document::Disclosure, &bytes).map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["kind"], "disclosure");
    assert_eq!(rejected[0]["reason"], "base64");
    assert!(rejected[0].get("bytes").is_none_or(Value::is_null));
}

fn encoded(value: &Value) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(serde_json::to_vec(value).unwrap())
}

/// La copia de ensayo cambia el texto de la primera revelación y deja lo
/// demás como estaba.
#[test]
fn altered_presentation_changes_only_the_text_of_its_first_disclosure() {
    let first = encoded(&disclosure_salted("sal"));
    let altered = altered::altered_presentation(&format!("recibo~{first}~otra~")).unwrap();
    let parts: Vec<_> = altered.split('~').collect();
    assert_eq!((parts[0], parts[2], parts[3]), ("recibo", "otra", ""));
    let changed: Value =
        serde_json::from_slice(&BASE64_URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    let mut expected = disclosure_salted("sal");
    expected[2]["text"] = "Texto ficticio!".into();
    assert_eq!(changed, expected);
}

/// Sin una primera revelación con un mensaje de texto no hay nada que
/// alterar: no se inventa una copia.
#[test]
fn presentation_without_a_first_disclosure_with_text_is_not_altered() {
    for presentation in [
        "recibo".to_owned(),
        "recibo~".to_owned(),
        "recibo~!!!~".to_owned(),
        format!("recibo~{}~", BASE64_URL_SAFE_NO_PAD.encode("no es JSON")),
        format!("recibo~{}~", encoded(&json!(["sal", "m001"]))),
        format!(
            "recibo~{}~",
            encoded(&json!(["sal", "m001", {"alias": "A"}]))
        ),
        format!(
            "recibo~{}~",
            encoded(&json!(["sal", "m001", {"alias": "A", "text": 7}]))
        ),
    ] {
        assert_eq!(
            altered::altered_presentation(&presentation),
            Err(Error::Format),
            "{presentation}"
        );
    }
}

/// Una petición no lleva entrega que alterar.
#[test]
fn altered_copy_of_a_request_is_refused() {
    let request = include_bytes!("../../../../../examples/interop/02-pedir-contexto.slines");
    assert_eq!(altered_copy(request), Err(Error::Format));
}

/// El mismo texto con su último carácter cambiado por otro del alfabeto que
/// deja bits sobrantes: pasa el patrón del esquema y no es canónico.
fn not_canonical(text: &str) -> String {
    let mut changed = text.to_owned();
    changed.pop();
    changed.push('B');
    changed
}

/// El documento se rechaza una vez por un base64url que no es canónico.
fn assert_not_canonical(document: Document, value: &Value, kind: &str) {
    compile_schemas_outside_any_capture();
    let bytes = serde_json::to_vec(value).unwrap();
    let (result, events) = capture(|| read_document(document, &bytes).map(|_| ()));
    assert_eq!(result, Err(Error::Format), "{kind}");
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1, "{kind}");
    assert_eq!(rejected[0]["kind"], kind);
    assert_eq!(rejected[0]["reason"], "base64");
}

/// Una coordenada de la clave o un identificador de recibo solo tienen una
/// forma de escribirse: dos textos distintos no pueden nombrar el mismo valor.
#[test]
fn key_coordinate_or_receipt_identifier_that_is_not_canonical_is_rejected() {
    let mut initial: Value = serde_json::from_slice(INITIAL).unwrap();
    for coordinate in ["x", "y"] {
        let mut envelope = initial.clone();
        envelope["key"][coordinate] =
            not_canonical(initial["key"][coordinate].as_str().unwrap()).into();
        assert_not_canonical(Document::Envelope, &envelope, "envelope");
    }
    let request = include_bytes!("../../../../../examples/interop/02-pedir-contexto.slines");
    let mut request: Value = serde_json::from_slice(request).unwrap();
    request["receiptId"] = not_canonical(request["receiptId"].as_str().unwrap()).into();
    assert_not_canonical(Document::Envelope, &request, "envelope");
    let (_, payload) = read_compact(initial["delivery"].take().as_str().unwrap()).unwrap();
    let mut delivery: Value = serde_json::from_slice(&payload).unwrap();
    delivery["receiptId"] = not_canonical(delivery["receiptId"].as_str().unwrap()).into();
    assert_not_canonical(Document::Delivery, &delivery, "delivery");
}

/// El límite de cada documento es inclusivo: uno de exactamente su tamaño
/// máximo se lee, y aquí se rechaza por no ser JSON; con un byte más ni se
/// lee.
#[test]
fn document_of_exactly_its_limit_is_read_and_one_more_byte_is_a_limit_error() {
    use crate::limits::{DISCLOSURE_LIMIT, HEADER_LIMIT, RECEIPT_LIMIT};
    for (document, limit) in [
        (Document::Header, HEADER_LIMIT),
        (Document::Disclosure, DISCLOSURE_LIMIT),
        (Document::Receipt, RECEIPT_LIMIT),
        (Document::Delivery, DELIVERY_LIMIT),
    ] {
        let at_limit = vec![b'a'; limit];
        assert_eq!(
            read_document(document, &at_limit).err(),
            Some(Error::Format)
        );
        let over = vec![b'a'; limit + 1];
        assert_eq!(read_document(document, &over).err(), Some(Error::Limit));
    }
}

/// Los límites del formato son parte de él: otra implementación los aplica
/// con estos mismos números, y cambiarlos es cambiar el formato.
#[test]
fn format_limits_are_the_published_ones() {
    use crate::limits::{
        DISCLOSURE_LIMIT, HEADER_LIMIT, LABEL_LIMIT, LINE_LIMIT, PARTICIPANT_LIMIT,
        PRESENTATION_LIMIT, RECEIPT_LIMIT, RECORD_LIMIT, REQUEST_LIMIT, SALT_MAX_BYTES,
        SALT_MIN_BYTES, TEXT_LIMIT,
    };
    use crate::transcript::INPUT_LIMIT;
    const MIB: usize = 1 << 20;
    const KIB: usize = 1 << 10;
    for (limit, published) in [
        (DELIVERY_LIMIT, 12 * MIB),
        (INPUT_LIMIT, 10 * MIB),
        (PRESENTATION_LIMIT, 8 * MIB),
        (RECEIPT_LIMIT, 256 * KIB),
        (DISCLOSURE_LIMIT, 32 * KIB),
        (TEXT_LIMIT, 8192),
        (REQUEST_LIMIT, 4096),
        (ENCODED_HEADER_LIMIT, 1366),
        (HEADER_LIMIT, 1024),
        (LINE_LIMIT, 256),
        (LABEL_LIMIT, 64),
        (SALT_MAX_BYTES, 64),
        (SALT_MIN_BYTES, 16),
        (RECORD_LIMIT, 50_000),
        (PARTICIPANT_LIMIT, 26),
    ] {
        assert_eq!(limit, published);
    }
}

/// El error del protocolo se escribe como su código estable, sin más texto.
#[test]
fn protocol_error_is_written_as_its_stable_code() {
    for (error, code) in [
        (Error::Format, "PROTO_FORMAT"),
        (Error::Version, "PROTO_VERSION"),
        (Error::Limit, "PROTO_LIMIT"),
        (Error::Profile, "PROTO_PROFILE"),
        (Error::Draft, "PROTO_DRAFT"),
        (Error::Internal, "PROTO_INTERNAL"),
        (Error::Signature, "PROTO_SIGNATURE"),
        (Error::UnknownReceipt, "PROTO_UNKNOWN_RECEIPT"),
        (Error::ReceiptConflict, "PROTO_RECEIPT_CONFLICT"),
        (Error::CompareMismatch, "PROTO_COMPARE_MISMATCH"),
        (Error::RequestMismatch, "PROTO_REQUEST_MISMATCH"),
        (Error::AlreadyExposed, "PROTO_ALREADY_EXPOSED"),
        (Error::StalePreview, "PROTO_STALE_PREVIEW"),
        (Error::ConsentRequired, "PROTO_CONSENT_REQUIRED"),
        (Error::Filler, "PROTO_FILLER"),
    ] {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
}
