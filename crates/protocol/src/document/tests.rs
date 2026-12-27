//! Registro de la lectura de documentos: rechazos una sola vez, sin contenido ni tamaños privados.
use super::*;
use crate::limits::REQUEST_LIMIT;
use sealedlines_diagnostics::testing::{capture, named};
const INITIAL: &[u8] = include_bytes!("../../../../examples/interop/01-inicial.slines");

/// Cabecera un byte por encima de su límite.
const OVERSIZED_HEADER: [u8; 1025] = [b'a'; 1025];

/// Documento que debe rechazarse y lo que el registro dice de ello.
struct Rejected<'a> {
    document: Document,
    bytes: &'a [u8],
    code: &'static str,
    kind: &'static str,
    limit: Option<usize>,
    reason: Option<&'static str>,
}
/// Rechazos por tamaño o por versión: sin motivo de formato.
fn limit_and_version_rejections(long: &str) -> [Rejected<'_>; 3] {
    [
        Rejected {
            document: Document::Header,
            bytes: &OVERSIZED_HEADER,
            code: "PROTO_LIMIT",
            kind: "header",
            limit: Some(1024),
            reason: None,
        },
        Rejected {
            document: Document::Envelope,
            bytes: long.as_bytes(),
            code: "PROTO_LIMIT",
            kind: "envelope",
            limit: Some(REQUEST_LIMIT),
            reason: None,
        },
        Rejected {
            document: Document::Envelope,
            bytes: br#"{"v":2,"kind":"CENTINELA"}"#,
            code: "PROTO_VERSION",
            kind: "envelope",
            limit: None,
            reason: None,
        },
    ]
}
/// Rechazos de formato, cada uno con su motivo.
fn format_rejections(deep: &str) -> [Rejected<'_>; 4] {
    [
        Rejected {
            document: Document::Envelope,
            bytes: br#"{"v":1,"kind":"CENTINELA"}"#,
            code: "PROTO_FORMAT",
            kind: "envelope",
            limit: None,
            reason: Some("schema"),
        },
        Rejected {
            document: Document::Receipt,
            bytes: br#"{"CENTINELA":1,"CENTINELA":2}"#,
            code: "PROTO_FORMAT",
            kind: "receipt",
            limit: None,
            reason: Some("duplicate_key"),
        },
        Rejected {
            document: Document::Disclosure,
            bytes: deep.as_bytes(),
            code: "PROTO_FORMAT",
            kind: "disclosure",
            limit: None,
            reason: Some("depth"),
        },
        Rejected {
            document: Document::Delivery,
            bytes: br#"["CENTINELA""#,
            code: "PROTO_FORMAT",
            kind: "delivery",
            limit: None,
            reason: Some("syntax"),
        },
    ]
}
fn assert_rejected_once(rejected: &Rejected<'_>) {
    let Rejected {
        document,
        bytes,
        code,
        kind,
        limit,
        reason,
    } = *rejected;
    let (result, events) = capture(|| read_document(document, bytes).map(|_| ()));
    assert_eq!(result.unwrap_err().code(), code);
    assert_eq!(events.len(), 1, "{kind} {code}");
    let event = named(&events, "document.rejected")[0];
    assert_eq!(event["level"], "DEBUG");
    assert_eq!(event["error_code"], code);
    assert_eq!(event["kind"], kind);
    if kind == "disclosure" {
        assert!(event.get("bytes").is_none(), "{event}");
    } else {
        assert_eq!(event["bytes"], bytes.len());
    }
    assert_eq!(
        event.get("limit").and_then(Value::as_u64),
        limit.map(|l| u64::try_from(l).unwrap())
    );
    assert_eq!(event.get("reason").and_then(Value::as_str), reason);
    let line = event.to_string();
    assert!(!line.contains("CENTINELA") && !line.contains("[redacted]"));
}
/// Variable que distingue al proceso hijo de la prueba siguiente.
const FIRST_DOCUMENT: &str = "SEALEDLINES_TEST_READS_THE_FIRST_DOCUMENT";

/// Los contratos embebidos se compilan al leer el primer documento del
/// proceso, y lo dice un único evento con cuántos son. La prueba se relanza
/// a sí misma para que ese primer documento sea el suyo.
#[test]
fn log_schemas_are_compiled_once_and_announced_with_their_count() {
    let read = || capture(|| read_document(Document::Envelope, INITIAL).map(|_| ()));
    if std::env::var_os(FIRST_DOCUMENT).is_some() {
        let (first, events) = read();
        assert_eq!(first, Ok(()));
        let initialized = named(&events, "schema.initialized");
        assert_eq!(initialized.len(), 1);
        assert_eq!(initialized[0]["level"], "DEBUG");
        assert_eq!(initialized[0]["count"], 8);
        let (_, events) = read();
        assert!(named(&events, "schema.initialized").is_empty());
        return;
    }
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "document::tests::log_schemas_are_compiled_once_and_announced_with_their_count",
            "--exact",
        ])
        .env(FIRST_DOCUMENT, "1")
        .output()
        .unwrap();
    let output = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success(), "{output}");
    // El hijo ejecutó la prueba: no se quedó sin encontrarla.
    assert!(output.contains("1 passed"), "{output}");
}

/// Los esquemas se compilan una vez por proceso y lo anuncian con
/// `schema.initialized`: se fuerza aquí para que ese evento no caiga dentro
/// de una captura que cuenta eventos.
fn compile_schemas_outside_any_capture() {
    assert!(read_document(Document::Envelope, INITIAL).is_ok());
}
#[test]
fn log_document_over_its_limit_or_of_another_version_is_rejected_once() {
    compile_schemas_outside_any_capture();
    let long = format!(
        r#"{{"v":1,"kind":"request","relleno":"{}"}}"#,
        "CENTINELA".repeat(600)
    );
    for rejected in &limit_and_version_rejections(&long) {
        assert_rejected_once(rejected);
    }
}
#[test]
fn log_malformed_document_is_rejected_once_with_its_reason() {
    compile_schemas_outside_any_capture();
    let deep = format!("{}0{}", "[".repeat(13), "]".repeat(13));
    for rejected in &format_rejections(&deep) {
        assert_rejected_once(rejected);
    }
}
#[test]
fn log_rejected_disclosure_never_reports_its_size() {
    // Una revelación con el texto vacío y otra que supera su límite.
    let salt = BASE64_URL_SAFE_NO_PAD.encode([7; 16]);
    let empty = format!(r#"["{salt}","m001",{{"alias":"A","text":" "}}]"#);
    let long = format!(
        r#"["{salt}","m001",{{"alias":"A","text":"{}"}}]"#,
        "é".repeat(5000)
    );
    let huge = vec![b' '; 32 * 1024 + 1];
    for (bytes, code) in [
        (empty.as_bytes(), "PROTO_PROFILE"),
        (long.as_bytes(), "PROTO_LIMIT"),
        (huge.as_slice(), "PROTO_LIMIT"),
        (b"[".as_slice(), "PROTO_FORMAT"),
    ] {
        let (result, events) = capture(|| read_document(Document::Disclosure, bytes).map(|_| ()));
        assert_eq!(result.unwrap_err().code(), code);
        let rejected = named(&events, "document.rejected");
        assert_eq!(rejected.len(), 1, "{code}");
        assert_eq!(rejected[0]["kind"], "disclosure");
        assert_eq!(rejected[0]["error_code"], code);
        assert!(rejected[0].get("bytes").is_none(), "{}", rejected[0]);
        // Los tamaños cortos coincidirían por azar con la fecha del evento.
        let size = bytes.len().to_string();
        assert!(
            size.len() < 4 || !rejected[0].to_string().contains(&size),
            "el tamaño del mensaje no puede salir"
        );
    }
}
#[test]
fn log_rejected_document_that_is_not_a_disclosure_keeps_its_size() {
    // Los demás documentos conservan su tamaño.
    let (_, events) = capture(|| read_document(Document::Envelope, b"{}").map(|_| ()));
    assert_eq!(named(&events, "document.rejected")[0]["bytes"], 2);
}
#[test]
fn log_nested_rejection_is_reported_by_the_innermost_document() {
    // Cabecera JOSE con un campo que el esquema no admite.
    let header = BASE64_URL_SAFE_NO_PAD.encode(br#"{"alg":"ES256","CENTINELA":1}"#);
    let compact = format!("{header}.e30.{}", BASE64_URL_SAFE_NO_PAD.encode([0; 64]));
    let mut envelope: Value = serde_json::from_slice(INITIAL).unwrap();
    envelope["delivery"] = compact.into();
    let bytes = serde_json::to_vec(&envelope).unwrap();
    let (result, events) = capture(|| read_document(Document::Envelope, &bytes).map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["kind"], "header");
    assert_eq!(rejected[0]["reason"], "schema");
    assert!(
        !serde_json::to_string(&events)
            .unwrap()
            .contains("CENTINELA")
    );
}
#[test]
fn log_compact_without_its_three_segments_is_rejected_once_naming_them() {
    // Ningún punto, y uno solo.
    for compact in ["a", "a.b"] {
        let (result, events) = capture(|| read_compact(compact).map(|_| ()));
        assert_eq!(result, Err(Error::Format), "{compact}");
        assert_eq!(events.len(), 1, "{compact}");
        assert_eq!(events[0]["kind"], "compact");
        assert_eq!(events[0]["reason"], "segments");
        assert_eq!(events[0]["bytes"], compact.len());
    }
}
/// Un compacto válido con un cuarto segmento detrás tampoco tiene tres: lo
/// que sobra no se ignora.
#[test]
fn log_compact_with_a_fourth_segment_is_rejected_naming_the_segments() {
    let envelope: Value = serde_json::from_slice(INITIAL).unwrap();
    let valid = envelope["delivery"].as_str().unwrap();
    assert!(read_compact(valid).is_ok());
    let extended = format!("{valid}.x");
    let (result, events) = capture(|| read_compact(&extended).map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["kind"], "compact");
    assert_eq!(events[0]["reason"], "segments");
    assert_eq!(events[0]["bytes"], extended.len());
}
/// El borde está en el tercer separador: con dos hay tres segmentos, aunque
/// estén vacíos, y lo que se rechaza es lo que traen; con tres ya sobra uno.
/// Da igual cuántos más vengan detrás: un texto hecho solo de separadores se
/// rechaza por lo mismo que el que trae uno de más.
#[test]
fn log_compact_made_of_separators_is_rejected_for_its_segments_from_the_third() {
    let (result, events) = capture(|| read_compact("..").map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    assert_eq!(events.len(), 1);
    // Tres segmentos vacíos: lo que no vale es la cabecera, que no es JSON.
    assert_eq!(events[0]["kind"], "header");
    assert_eq!(events[0]["reason"], "syntax");
    for separators in [3, 4, 1 << 16] {
        let compact = ".".repeat(separators);
        let (result, events) = capture(|| read_compact(&compact).map(|_| ()));
        assert_eq!(result, Err(Error::Format), "{separators}");
        assert_eq!(events.len(), 1, "{separators}");
        assert_eq!(events[0]["kind"], "compact");
        assert_eq!(events[0]["reason"], "segments", "{separators}");
        assert_eq!(events[0]["bytes"], separators);
    }
}
/// Los límites de un JWS compacto y de su cabecera, y el tamaño que queda en
/// el registro, cuentan bytes. Lo guardado puede no ser ASCII: con letras de
/// dos bytes, lo que pasa del límite en bytes sin pasarlo en caracteres se
/// rechaza por su tamaño, no por lo que venga después.
#[test]
fn log_compact_limits_and_logged_size_count_bytes() {
    use crate::limits::{DELIVERY_LIMIT, ENCODED_HEADER_LIMIT};
    let signature = BASE64_URL_SAFE_NO_PAD.encode([0; 64]);
    let whole = "é".repeat(DELIVERY_LIMIT / 2 + 1);
    let header = format!(
        "{}.e30.{signature}",
        "é".repeat(ENCODED_HEADER_LIMIT / 2 + 1)
    );
    for (compact, limit) in [
        (whole.as_str(), DELIVERY_LIMIT),
        (header.as_str(), ENCODED_HEADER_LIMIT),
    ] {
        assert!(compact.chars().count() <= limit && compact.len() > limit);
        let (result, events) = capture(|| read_compact(compact).map(|_| ()));
        assert_eq!(result, Err(Error::Limit), "{limit}");
        assert_eq!(events.len(), 1, "{limit}");
        assert_eq!(events[0]["kind"], "compact");
        assert_eq!(events[0]["limit"], limit);
        assert_eq!(events[0]["bytes"], compact.len());
    }
}
#[test]
fn log_valid_documents_only_at_trace_and_never_per_disclosure() {
    // El sobre y, dentro, la entrega firmada con sus revelaciones.
    let (result, events) = capture(|| {
        let envelope = read_document(Document::Envelope, INITIAL)?;
        let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap_or_default())?;
        read_document(Document::Delivery, &payload).map(|_| ())
    });
    assert!(result.is_ok());
    let read = named(&events, "document.read");
    assert!(read.iter().any(|event| event["kind"] == "delivery"));
    for event in &events {
        if event["event_name"] != "schema.initialized" {
            assert_eq!(event["level"], "TRACE");
            assert_ne!(event["kind"], "disclosure");
        }
    }
    let envelopes: Vec<_> = read
        .iter()
        .filter(|event| event["kind"] == "envelope")
        .collect();
    assert_eq!(envelopes.len(), 1);
    assert_eq!(envelopes[0]["bytes"], INITIAL.len());
}

/// Respalda el único `expect` de los esquemas: los ocho contratos embebidos
/// son JSON, JSON Schema 2020-12 válido y compilables sin red.
#[test]
fn embedded_schemas_compile() {
    assert!(schemas::compile_all().is_ok());
}
mod delivery;
mod envelope;
mod shape;
