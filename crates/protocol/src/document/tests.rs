use super::*;
use crate::REQUEST_LIMIT;
use sealedlines_diagnostics::testing::{capture, named};
const INITIAL: &[u8] = include_bytes!("../../../../examples/interop/01-inicial.slines");

#[test]
fn log_document_rejection_once_with_kind_and_cause() {
    let long = format!(
        r#"{{"v":1,"kind":"request","relleno":"{}"}}"#,
        "CENTINELA".repeat(600)
    );
    let deep = format!("{}0{}", "[".repeat(13), "]".repeat(13));
    for (document, bytes, code, kind, limit, reason) in [
        (
            Document::Header,
            [b'a'; 1025].as_slice(),
            "PROTO_LIMIT",
            "header",
            Some(1024),
            None,
        ),
        (
            Document::Envelope,
            long.as_bytes(),
            "PROTO_LIMIT",
            "envelope",
            Some(REQUEST_LIMIT),
            None,
        ),
        (
            Document::Envelope,
            br#"{"v":2,"kind":"CENTINELA"}"#,
            "PROTO_VERSION",
            "envelope",
            None,
            None,
        ),
        (
            Document::Envelope,
            br#"{"v":1,"kind":"CENTINELA"}"#,
            "PROTO_FORMAT",
            "envelope",
            None,
            Some("schema"),
        ),
        (
            Document::Receipt,
            br#"{"CENTINELA":1,"CENTINELA":2}"#,
            "PROTO_FORMAT",
            "receipt",
            None,
            Some("duplicate_key"),
        ),
        (
            Document::Disclosure,
            deep.as_bytes(),
            "PROTO_FORMAT",
            "disclosure",
            None,
            Some("depth"),
        ),
        (
            Document::Delivery,
            br#"["CENTINELA""#,
            "PROTO_FORMAT",
            "delivery",
            None,
            Some("syntax"),
        ),
    ] {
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
            limit.map(|l| l as u64)
        );
        assert_eq!(event.get("reason").and_then(Value::as_str), reason);
        let line = event.to_string();
        assert!(!line.contains("CENTINELA") && !line.contains("[redacted]"));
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
    assert!(result.is_err());
    let rejected = named(&events, "document.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["kind"], "header");
    assert!(
        !serde_json::to_string(&events)
            .unwrap()
            .contains("CENTINELA")
    );

    let (result, events) = capture(|| read_compact("a.b").map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["kind"], "compact");
    assert_eq!(events[0]["reason"], "segments");
    assert_eq!(events[0]["bytes"], 3);
}
#[test]
fn log_valid_documents_only_at_trace_and_never_per_disclosure() {
    let (result, events) = capture(|| read_document(Document::Envelope, INITIAL).map(|_| ()));
    assert!(result.is_ok());
    let read = named(&events, "document.read");
    assert!(!read.is_empty());
    for event in &events {
        if event["event_name"] != "schema.initialized" {
            assert_eq!(event["level"], "TRACE");
            assert_ne!(event["kind"], "disclosure");
        }
    }
    assert_eq!(read.last().unwrap()["kind"], "envelope");
    assert_eq!(read.last().unwrap()["bytes"], INITIAL.len());
}
