//! Registro del recorrido completo: ni contenido, ni identificadores, ni material firmado.
use super::*;
use crate::test_support::TestEntropy;

/// Etiquetas, cuerpos y destino que el registro no puede citar.
const SENTINELS: [&str; 6] = [
    "ETIQUETA_CENTINELA",
    "OTRA_CENTINELA",
    "CUERPO_CENTINELA_UNO",
    "CUERPO_CENTINELA_DOS",
    "CUERPO_CENTINELA_TRES",
    "DESTINO_CENTINELA",
];
const TEXT: &str = "21/12/26, 9:15 - ETIQUETA_CENTINELA: CUERPO_CENTINELA_UNO\n21/12/26, 9:16 - ETIQUETA_CENTINELA: CUERPO_CENTINELA_DOS\ncontinúa CUERPO_CENTINELA_DOS\n21/12/26, 9:17 - OTRA_CENTINELA: CUERPO_CENTINELA_TRES\n";

/// Segmentos base64url de todo lo firmado dentro de un archivo de intercambio.
fn segments(file: &[u8], into: &mut Vec<String>) {
    let envelope: serde_json::Value = serde_json::from_slice(file).unwrap();
    for field in ["receiptId", "requestId"] {
        if let Some(id) = envelope.get(field).and_then(|v| v.as_str()) {
            into.push(id.into());
        }
    }
    if let Some(key) = envelope.get("key") {
        into.push(key["x"].as_str().unwrap().into());
        into.push(key["y"].as_str().unwrap().into());
    }
    let Some(delivery) = envelope.get("delivery").and_then(|v| v.as_str()) else {
        return;
    };
    into.extend(delivery.split('.').map(str::to_owned));
    let (_, payload) = crate::test_support::read_compact(delivery).unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&payload).unwrap();
    into.push(payload["receiptId"].as_str().unwrap().into());
    if let Some(id) = payload.get("requestId").and_then(|v| v.as_str()) {
        into.push(id.into());
    }
    into.extend(
        payload["presentation"]
            .as_str()
            .unwrap()
            .split(['~', '.'])
            .filter(|part| !part.is_empty())
            .map(str::to_owned),
    );
}

/// Un cotejo con una referencia ajena y después con la del recibo.
fn compare_wrong_then_right(viewer: &mut ViewerCase, receipt_id: &str) {
    use crate::Comparison::{Matched, Mismatch};
    assert_eq!(viewer.compare_receipt("REFERENCIA_CENTINELA"), Mismatch);
    assert_eq!(viewer.compare_receipt(receipt_id), Matched);
}

/// Recorrido completo con rechazos. Devuelve lo que no puede aparecer en el registro.
fn full_flow_with_rejections(text: &str) -> Vec<String> {
    let mut secrets = Vec::new();
    // Rechazos con el mismo contenido: tampoco pueden citarlo.
    assert!(
        ImportSession::parse(format!("{text}21-12-26 9:15 CUERPO_CENTINELA_UNO").as_bytes())
            .is_err()
    );
    let mut session = parse(text);
    assert!(session.review_range(1, 9).is_err());
    let review = session.review_range(1, 3).unwrap();
    let mut source = issue_v1(
        session
            .accept(&review, crate::test_support::ALL_CONFIRMED)
            .unwrap(),
        "DESTINO_CENTINELA".into(),
    )
    .unwrap();
    secrets.push(source.receipt_id().to_owned());
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap());
    secrets.push(viewer.receipt_id().to_owned());
    compare_wrong_then_right(&mut viewer, source.receipt_id());
    secrets.push("REFERENCIA_CENTINELA".into());
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    viewer.make_request(2, &mut TestEntropy).unwrap();
    let denied = viewer.make_request(1, &mut TestEntropy).unwrap();
    assert!(
        source
            .decide_now(source.preview_request_now(&denied).unwrap(), Decision::Deny)
            .unwrap()
            .is_none()
    );
    let grant = source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    assert!(source.preview_request_now(&request).is_err());
    // Una entrega manipulada pasa por los rechazos de verificación.
    let mut tampered = grant.clone();
    let at = tampered.len() - 12;
    tampered[at] = if tampered[at] == b'A' { b'B' } else { b'A' };
    assert!(viewer.incorporate(&tampered).is_err());
    viewer.incorporate(&grant).unwrap();
    viewer.incorporate(&grant).unwrap();
    assert!(viewer.incorporate(&request).is_err());
    // Guardar y restaurar repite toda la verificación.
    let stored = source.snapshot().unwrap();
    SourceCase::restore(&stored).unwrap();
    ViewerCase::restore(&viewer.snapshot().unwrap()).unwrap();
    let mut damaged = stored.to_vec();
    let at = damaged.len() / 2;
    damaged[at] ^= 1;
    let _ = SourceCase::restore(&damaged);
    for file in [&initial, &request, &denied, &grant] {
        segments(file, &mut secrets);
    }
    secrets
}

/// El mismo recorrido sin rechazos, hasta incorporar la ampliación.
fn accepted_flow(text: &str) {
    let mut session = parse(text);
    let review = session.review_range(1, 3).unwrap();
    let mut source = issue_v1(
        session
            .accept(&review, crate::test_support::ALL_CONFIRMED)
            .unwrap(),
        "DESTINO_CENTINELA".into(),
    )
    .unwrap();
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap());
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant = source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    viewer.incorporate(&grant).unwrap();
}

/// Ni centinelas ni material firmado en el registro, y todos los eventos esperados.
fn assert_full_flow_leaks_nothing(
    events: &[serde_json::Value],
    secrets: &[String],
    sentinels: &[&str],
) {
    let all = serde_json::to_string(&events).unwrap();
    for sentinel in sentinels {
        assert!(!all.contains(sentinel), "{sentinel}");
    }
    assert!(secrets.len() > 20);
    for secret in secrets {
        assert!(secret.len() >= 16, "segmento demasiado corto para buscarlo");
        assert!(
            !all.contains(secret.as_str()),
            "material firmado o identificador en el registro"
        );
    }
    assert!(!all.contains("[redacted]"));
    assert!(!all.contains("urn:uuid"));
    for event in events {
        assert!(event["event_name"].is_string(), "{event}");
        assert!(event["message"].is_string(), "{event}");
    }
    for name in [
        "import.parsed",
        "import.rejected",
        "import.accepted",
        "issuance.created",
        "delivery.signed",
        "signature.verified",
        "signature.rejected",
        "request.prepared",
        "request.rejected",
        "delivery.rejected",
        "case.restored",
        "case.snapshot",
        "document.read",
    ] {
        assert!(!named(events, name).is_empty(), "{name}");
    }
}

#[test]
fn log_full_flow_leaks_no_content_identifiers_or_signed_material() {
    let (secrets, events) = capture(|| full_flow_with_rejections(TEXT));
    assert_full_flow_leaks_nothing(&events, &secrets, &SENTINELS);
}

#[test]
fn log_accepted_flow_at_info_level_leaves_only_the_transitions() {
    // Con el nivel INFO el mismo recorrido deja solo las transiciones.
    let config = Config {
        level: tracing::level_filters::LevelFilter::INFO,
        format: Format::Json,
        burst: u32::MAX,
        ..Config::default()
    };
    let ((), lines) = capture_lines(&config, || accepted_flow(TEXT));
    let names: Vec<_> = lines
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["event_name"].clone())
        .collect();
    assert_eq!(
        names,
        ["import.parsed", "import.accepted", "issuance.created"]
    );
}
