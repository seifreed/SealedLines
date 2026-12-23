//! La sesión móvil contra los ejemplos públicos: mismo veredicto que el
//! visor de escritorio, por archivo y por códigos.
use super::{Compared, FILE_LIMIT, Line, Report, Scan, Session};
use sealedlines_protocol::{altered_copy, codes::matrices, test_support::render};

const INITIAL: &[u8] = include_bytes!("../../../../examples/interop/01-inicial.slines");
const REQUEST: &[u8] = include_bytes!("../../../../examples/interop/02-pedir-contexto.slines");
const GRANT: &[u8] = include_bytes!("../../../../examples/interop/03-ampliacion.slines");
const OTHER: &[u8] = include_bytes!("../../../../examples/interop/05-otro-recibo.slines");
const INITIAL_V2: &[u8] = include_bytes!("../../../../examples/interop-v2/01-inicial.slines");
/// `receiptId` de `examples/interop/esperado.json`.
const RECEIPT_ID: &str = "456Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ";

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;
type Outcome = Fallible<()>;
/// Imagen de cámara: ancho, alto y luminancia.
type Image = (i64, i64, Vec<u8>);

/// Imágenes de cámara de cada código de un envío, en orden.
fn frames(bytes: &[u8]) -> Fallible<Vec<Image>> {
    matrices(bytes)?
        .iter()
        .map(|matrix| {
            let (width, height, luma) = render(matrix, 4, 16)?;
            Ok((i64::try_from(width)?, i64::try_from(height)?, luma))
        })
        .collect()
}

/// Lee con la cámara todas las imágenes y devuelve el último estado.
fn scan_all(session: &mut Session, bytes: &[u8]) -> Fallible<Scan> {
    let mut last = Scan::Idle;
    for (width, height, luma) in frames(bytes)? {
        last = session.scan(width, height, &luma);
    }
    Ok(last)
}

fn private(position: u16) -> Line {
    Line {
        position,
        alias: None,
        text: None,
    }
}

/// Veredicto esperado del ejemplo inicial: solo la posición 3 a la vista.
fn expected_initial() -> Report {
    Report::Verified {
        receipt_id: RECEIPT_ID.to_owned(),
        lines: vec![
            private(1),
            private(2),
            Line {
                position: 3,
                alias: Some("B".to_owned()),
                text: Some("Si haces eso, no vuelvas mañana.".to_owned()),
            },
        ],
    }
}

fn code_of(report: &Report) -> Option<&'static str> {
    match report {
        Report::Rejected { code, .. } => Some(code),
        Report::Verified { .. } | Report::Unsupported { .. } => None,
    }
}

#[test]
fn initial_delivery_is_verified_with_reference_and_positions() {
    assert_eq!(Session::default().open(INITIAL), expected_initial());
}

#[test]
fn v2_initial_delivery_shows_the_whole_bucket() {
    let Report::Verified { lines, .. } = Session::default().open(INITIAL_V2) else {
        panic!("la entrega v2 de ejemplo debe comprobarse");
    };
    assert_eq!(lines.len(), 16);
}

#[test]
fn altered_delivery_is_rejected() -> Outcome {
    let altered = altered_copy(INITIAL)?;
    let report = Session::default().open(&altered);
    assert_eq!(code_of(&report), Some("PROTO_SIGNATURE"));
    Ok(())
}

#[test]
fn unreadable_bytes_are_rejected() {
    let report = Session::default().open(b"no es un archivo de intercambio");
    assert_eq!(code_of(&report), Some("PROTO_FORMAT"));
}

#[test]
fn oversized_file_is_rejected_by_the_domain_limit() {
    let report = Session::default().open(&vec![b' '; FILE_LIMIT]);
    assert_eq!(code_of(&report), Some("PROTO_LIMIT"));
}

#[test]
fn grant_alone_is_not_verified() {
    let report = Session::default().open(GRANT);
    assert!(matches!(report, Report::Unsupported { kind: "grant", .. }));
}

#[test]
fn request_is_not_a_receipt() {
    let report = Session::default().open(REQUEST);
    assert!(matches!(
        report,
        Report::Unsupported {
            kind: "request",
            ..
        }
    ));
}

#[test]
fn verified_report_json_is_the_interface_contract() -> Outcome {
    let json = serde_json::to_string(&Session::default().open(INITIAL))?;
    assert_eq!(
        json,
        format!(
            "{{\"status\":\"verified\",\"receiptId\":\"{RECEIPT_ID}\",\"lines\":[\
             {{\"position\":1}},{{\"position\":2}},\
             {{\"position\":3,\"alias\":\"B\",\"text\":\"Si haces eso, no vuelvas mañana.\"}}]}}"
        )
    );
    Ok(())
}

#[test]
fn rejected_and_progress_json_are_the_interface_contract() -> Outcome {
    let rejected = serde_json::to_string(&Session::default().open(b"{}"))?;
    assert_eq!(
        rejected,
        "{\"status\":\"rejected\",\"code\":\"PROTO_FORMAT\",\"message\":\"No se puede leer esta entrega\"}"
    );
    let partial = serde_json::to_string(&Scan::Partial {
        received: 1,
        total: 2,
    })?;
    assert_eq!(
        partial,
        "{\"status\":\"partial\",\"received\":1,\"total\":2}"
    );
    assert_eq!(serde_json::to_string(&Scan::Idle)?, "{\"status\":\"idle\"}");
    assert_eq!(
        serde_json::to_string(&Compared::Matched)?,
        "{\"status\":\"matched\"}"
    );
    Ok(())
}

#[test]
fn scanned_codes_give_the_same_verdict_as_the_file() -> Outcome {
    let mut session = Session::default();
    assert_eq!(
        scan_all(&mut session, INITIAL)?,
        Scan::Complete {
            report: expected_initial()
        }
    );
    Ok(())
}

#[test]
fn first_code_reports_progress() -> Outcome {
    let images = frames(INITIAL)?;
    let (width, height, luma) = images.first().ok_or("sin tramas")?;
    let scan = Session::default().scan(*width, *height, luma);
    assert_eq!(
        scan,
        Scan::Partial {
            received: 1,
            total: images.len()
        }
    );
    Ok(())
}

#[test]
fn image_without_codes_is_idle() {
    let scan = Session::default().scan(64, 64, &[235; 64 * 64]);
    assert_eq!(scan, Scan::Idle);
}

#[test]
fn image_with_wrong_shape_is_a_notice() {
    let scan = Session::default().scan(64, 64, &[0; 10]);
    assert!(matches!(
        scan,
        Scan::Notice {
            code: "QR_IMAGE",
            ..
        }
    ));
}

#[test]
fn negative_dimensions_are_a_notice() {
    let scan = Session::default().scan(-1, 64, &[0; 64]);
    assert!(matches!(
        scan,
        Scan::Notice {
            code: "QR_IMAGE",
            ..
        }
    ));
}

#[test]
fn code_of_another_transfer_does_not_lose_progress() -> Outcome {
    let mut session = Session::default();
    let own = frames(INITIAL)?;
    let foreign = frames(OTHER)?;
    let (first, rest) = own.split_first().ok_or("sin tramas")?;
    session.scan(first.0, first.1, &first.2);
    let (width, height, luma) = foreign.first().ok_or("sin tramas")?;
    let scan = session.scan(*width, *height, luma);
    assert!(matches!(
        scan,
        Scan::Notice {
            code: "QR_FOREIGN",
            ..
        }
    ));
    let mut last = Scan::Idle;
    for (width, height, luma) in rest {
        last = session.scan(*width, *height, luma);
    }
    assert_eq!(
        last,
        Scan::Complete {
            report: expected_initial()
        }
    );
    Ok(())
}

#[test]
fn scanned_altered_delivery_is_rejected() -> Outcome {
    let altered = altered_copy(INITIAL)?;
    let Scan::Complete { report } = scan_all(&mut Session::default(), &altered)? else {
        panic!("el envío alterado debe completarse y rechazarse después");
    };
    assert_eq!(code_of(&report), Some("PROTO_SIGNATURE"));
    Ok(())
}

#[test]
fn dictated_reference_matches_ignoring_surrounding_spaces() {
    let mut session = Session::default();
    session.open(INITIAL);
    assert_eq!(
        session.compare(&format!("  {RECEIPT_ID}\n")),
        Compared::Matched
    );
}

#[test]
fn another_reference_is_a_mismatch() {
    let mut session = Session::default();
    session.open(INITIAL);
    assert!(matches!(
        session.compare("otra-referencia"),
        Compared::Mismatch { .. }
    ));
}

#[test]
fn nothing_to_compare_without_a_verified_receipt() {
    assert_eq!(
        Session::default().compare(RECEIPT_ID),
        Compared::Unavailable
    );
}

#[test]
fn rejected_file_forgets_the_previous_receipt() {
    let mut session = Session::default();
    session.open(INITIAL);
    session.open(b"{}");
    assert_eq!(session.compare(RECEIPT_ID), Compared::Unavailable);
}
