//! La sesión móvil contra los ejemplos públicos: mismo veredicto que el
//! visor de escritorio, por archivo y por códigos.
use super::{Compared, FILE_LIMIT, Line, Report, Scan, Segment, Session, VisibleLine};
use sealedlines_app::codes::draw;
use sealedlines_protocol::{
    Error, Operation, altered_copy, codes::CodeError, test_support::render,
};
use sealedlines_qr::QrCodes;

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
    draw(&QrCodes, bytes)?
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
                alias: Some(vec![Segment::Text("B".to_owned())]),
                text: Some(vec![Segment::Text(
                    "Si haces eso, no vuelvas mañana.".to_owned(),
                )]),
            },
        ],
    }
}

fn code_of(report: &Report) -> Option<&'static str> {
    match report {
        Report::Rejected { code } => Some(code),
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
    assert_eq!(report, Report::Unsupported { kind: "grant" });
}

#[test]
fn request_is_not_a_receipt() {
    let report = Session::default().open(REQUEST);
    assert_eq!(report, Report::Unsupported { kind: "request" });
}

/// Ejemplos del contrato JSON con la interfaz. Los mismos archivos alimentan
/// las pruebas Java de la aplicación: si una proyección cambia, fallan ambas.
macro_rules! contract {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../mobile/android/app/src/test/resources/contract/",
            $name
        ))
    };
}

/// Afirma que la proyección se escribe exactamente como el ejemplo.
fn assert_contract(projection: &impl serde::Serialize, example: &str) -> Outcome {
    assert_eq!(serde_json::to_string(projection)?, example.trim_end());
    Ok(())
}

#[test]
fn report_json_is_the_interface_contract() -> Outcome {
    let mut session = Session::default();
    assert_contract(&session.open(INITIAL), contract!("verified.json"))?;
    assert_contract(&session.open(b"{}"), contract!("rejected.json"))?;
    assert_contract(&session.open(GRANT), contract!("unsupported-grant.json"))?;
    assert_contract(
        &session.open(REQUEST),
        contract!("unsupported-request.json"),
    )
}

/// Un texto revelado con una inversión de dirección y un alias con un espacio
/// de ancho cero cruzan a la interfaz con el código de cada uno, nunca con el
/// carácter: el teléfono no puede pintar el mensaje reordenado.
#[test]
fn revealed_text_crosses_with_its_invisible_characters_named() -> Outcome {
    let line = Line::from(VisibleLine::Revealed {
        position: 2,
        alias: "B\u{200b}".to_owned(),
        text: "abc\u{202e}dcba".to_owned(),
    });
    let report = Report::Verified {
        receipt_id: RECEIPT_ID.to_owned(),
        lines: vec![private(1), line],
    };
    let written = serde_json::to_string(&report)?;
    assert!(!written.contains(['\u{202e}', '\u{200b}']));
    assert!(!written.contains("\\u202e") && !written.contains("\\u200b"));
    assert_contract(&report, contract!("verified-marked.json"))
}

#[test]
fn scan_json_is_the_interface_contract() -> Outcome {
    let mut session = Session::default();
    assert_contract(
        &session.scan(64, 64, &[235; 64 * 64]),
        contract!("scan-idle.json"),
    )?;
    assert_contract(
        &session.scan(64, 64, &[0; 10]),
        contract!("scan-notice.json"),
    )?;
    let images = frames(INITIAL)?;
    let (width, height, luma) = images.first().ok_or("sin tramas")?;
    assert_contract(
        &session.scan(*width, *height, luma),
        contract!("scan-partial.json"),
    )?;
    assert_contract(
        &scan_all(&mut session, INITIAL)?,
        contract!("scan-complete.json"),
    )
}

#[test]
fn comparison_json_is_the_interface_contract() -> Outcome {
    let mut session = Session::default();
    assert_contract(
        &session.compare(RECEIPT_ID),
        contract!("compared-unavailable.json"),
    )?;
    session.open(INITIAL);
    assert_contract(
        &session.compare("otra-referencia"),
        contract!("compared-mismatch.json"),
    )?;
    assert_contract(
        &session.compare(RECEIPT_ID),
        contract!("compared-matched.json"),
    )
}

/// Todos los rechazos del dominio. El `match` de [`listed`] no compila si se
/// añade una variante sin incluirla aquí.
const REJECTIONS: [Error; 15] = [
    Error::Format,
    Error::Version,
    Error::Limit,
    Error::Profile,
    Error::Draft,
    Error::Internal,
    Error::Signature,
    Error::UnknownReceipt,
    Error::ReceiptConflict,
    Error::CompareMismatch,
    Error::RequestMismatch,
    Error::AlreadyExposed,
    Error::StalePreview,
    Error::ConsentRequired,
    Error::Filler,
];
/// Todos los avisos del lector de códigos, con la misma garantía.
const NOTICES: [CodeError; 7] = [
    CodeError::Empty,
    CodeError::TooLarge,
    CodeError::Frame,
    CodeError::Version,
    CodeError::Foreign,
    CodeError::Digest,
    CodeError::Image,
];

fn listed(rejection: Error, notice: CodeError) -> bool {
    let rejection = match rejection {
        Error::Format
        | Error::Version
        | Error::Limit
        | Error::Profile
        | Error::Draft
        | Error::Internal
        | Error::Signature
        | Error::UnknownReceipt
        | Error::ReceiptConflict
        | Error::CompareMismatch
        | Error::RequestMismatch
        | Error::AlreadyExposed
        | Error::StalePreview
        | Error::ConsentRequired
        | Error::Filler => REJECTIONS.contains(&rejection),
    };
    let notice = match notice {
        CodeError::Empty
        | CodeError::TooLarge
        | CodeError::Frame
        | CodeError::Version
        | CodeError::Foreign
        | CodeError::Digest
        | CodeError::Image => NOTICES.contains(&notice),
    };
    rejection && notice
}

/// Códigos que no son del dominio y que la interfaz también traduce:
/// `MOBILE_INTERNAL` lo envía este crate cuando no puede dar una respuesta
/// (un fallo a media operación o una proyección que no se deja escribir),
/// y también la frontera de cada plataforma cuando no puede atender una
/// petición; `MOBILE_UNREADABLE` lo pone la propia aplicación cuando no entiende
/// entera una respuesta del núcleo. Este crate nunca envía el segundo.
const OWN_CODES: [&str; 2] = ["MOBILE_INTERNAL", "MOBILE_UNREADABLE"];

/// Los códigos propios no pueden confundirse con un rechazo del dominio ni
/// con un aviso del lector.
#[test]
fn own_codes_are_not_domain_codes() {
    for code in OWN_CODES {
        assert!(REJECTIONS.iter().all(|rejection| rejection.code() != code));
        assert!(NOTICES.iter().all(|notice| notice.code() != code));
    }
    assert!(crate::INTERNAL.contains(OWN_CODES[0]));
    assert!(!crate::INTERNAL.contains(OWN_CODES[1]));
}

/// La interfaz traduce cada código con sus recursos. `codes.txt` enumera los
/// que el núcleo puede enviar; las pruebas Java exigen un texto para cada uno.
#[test]
fn every_code_the_core_can_send_is_in_the_interface_contract() {
    assert!(listed(Error::Format, CodeError::Frame));
    let mut expected = String::new();
    for rejection in REJECTIONS {
        expected.push_str(&format!("rejected {}\n", rejection.code()));
    }
    for code in OWN_CODES {
        expected.push_str(&format!("rejected {code}\n"));
    }
    for notice in NOTICES {
        expected.push_str(&format!("notice {}\n", notice.code()));
    }
    for kind in [Operation::Grant, Operation::Request] {
        expected.push_str(&format!("unsupported {}\n", kind.as_str()));
    }
    assert_eq!(contract!("codes.txt"), expected);
}

#[test]
fn internal_rejection_is_one_the_interface_can_read() {
    assert_eq!(
        crate::INTERNAL,
        contract!("rejected-internal.json").trim_end()
    );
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
    assert_eq!(scan, Scan::Notice { code: "QR_IMAGE" });
}

#[test]
fn negative_dimensions_are_a_notice() {
    let scan = Session::default().scan(-1, 64, &[0; 64]);
    assert_eq!(scan, Scan::Notice { code: "QR_IMAGE" });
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
    assert_eq!(scan, Scan::Notice { code: "QR_FOREIGN" });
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
    assert_eq!(
        session.compare("otra-referencia"),
        Compared::Mismatch {
            code: "PROTO_COMPARE_MISMATCH"
        }
    );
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
