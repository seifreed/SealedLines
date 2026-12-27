//! Formato v2, ida y vuelta: relleno hasta un cubo fijo, peticiones, consentimiento y restauración.
use super::*;
use crate::test_support::TestEntropy;

/// Un tramo de tres mensajes emitido en v2, en el punto del intercambio que
/// diga quien lo construye. El desplazamiento es fijo: en medio del cubo
/// salvo donde la prueba mira un extremo.
struct Padded {
    source: SourceCase,
    /// Posición del primer mensaje real en el recibo.
    first: u16,
    /// Una posición de relleno.
    filler: u16,
}

/// Desplazamiento de las pruebas que no miran un extremo del cubo.
const MIDDLE: u16 = 5;

fn issued() -> Padded {
    issued_at(MIDDLE)
}

/// El tramo tras `offset` posiciones de relleno. Con el tramo al principio
/// del cubo, el relleno que se señala es la última posición del recibo; si
/// no, la primera.
fn issued_at(offset: u16) -> Padded {
    let source = source_v2(3, offset);
    let first = source.first_position();
    assert_eq!(first, offset + 1);
    // La selección usa posiciones del recibo; el relleno no se puede elegir.
    let filler = if first > 1 { 1 } else { 16 };
    Padded {
        source,
        first,
        filler,
    }
}

/// Entrega inicial con el último mensaje y el lector que la abre.
fn opened() -> (Padded, ViewerCase, Vec<u8>) {
    opened_at(MIDDLE)
}

fn opened_at(offset: u16) -> (Padded, ViewerCase, Vec<u8>) {
    let mut padded = issued_at(offset);
    let preview = padded
        .source
        .preview_initial_now(&[padded.first + 2])
        .unwrap();
    let initial = padded.source.decide_now(preview, APPROVE).unwrap().unwrap();
    let viewer = ViewerCase::open(verify_initial(&initial).unwrap());
    (padded, viewer, initial)
}

/// El lector pidió además una posición de relleno, que la fuente solo
/// puede descartar, y el mensaje del medio, que la fuente concedió.
/// Devuelve esa ampliación sin incorporar.
fn granted() -> (Padded, ViewerCase, Vec<u8>, Vec<u8>) {
    let (mut padded, mut viewer, initial) = opened();
    viewer
        .make_request(padded.filler, &mut TestEntropy)
        .unwrap();
    let request = viewer
        .make_request(padded.first + 1, &mut TestEntropy)
        .unwrap();
    let grant = grant_of(&mut padded.source, &request, APPROVE);
    (padded, viewer, initial, grant)
}

/// Los tres mensajes reales a la vista del lector.
fn all_revealed() -> (Padded, ViewerCase) {
    let (mut padded, mut viewer, _, grant) = granted();
    viewer.incorporate(&grant).unwrap();
    let request = viewer.make_request(padded.first, &mut TestEntropy).unwrap();
    let grant = grant_of(&mut padded.source, &request, APPROVE_ALL);
    viewer.incorporate(&grant).unwrap();
    (padded, viewer)
}

#[test]
fn v2_issuance_pads_the_receipt_to_its_bucket() {
    let Padded { source, first, .. } = issued();
    assert_eq!(source.format_version(), 2);
    assert_eq!(source.receipt_positions(), 16);
    // El desplazamiento de estas pruebas es fijo: cinco de relleno delante.
    assert_eq!(first, 6);
}

#[test]
fn v2_filler_position_cannot_be_selected() {
    let Padded { source, filler, .. } = issued();
    assert!(matches!(
        source.preview_initial_now(&[filler]),
        Err(Error::Draft)
    ));
}

#[test]
fn v2_initial_preview_shows_the_whole_bucket_with_one_revealed_position() {
    let Padded { source, first, .. } = issued();
    let preview = source.preview_initial_now(&[first + 2]).unwrap();
    assert_eq!(preview.output().len(), 16);
    assert_eq!(
        preview
            .output()
            .iter()
            .filter(|l| matches!(l, VisibleLine::Revealed { .. }))
            .count(),
        1
    );
}

#[test]
fn v2_initial_delivery_declares_version_two_and_the_receipt_position() {
    let (Padded { first, .. }, _, initial) = opened();
    let (delivery, receipt) = signed(&initial);
    assert_eq!(delivery["v"], 2);
    assert_eq!(receipt["v"], 2);
    assert_eq!(receipt["n"], 16);
    assert_eq!(delivery["slots"], json!([first + 2]));
}

/// El visor ve las 16 posiciones y solo el mensaje revelado.
#[test]
fn v2_viewer_sees_the_padded_receipt_and_only_the_revealed_message() {
    let (Padded { first, .. }, _, initial) = opened();
    let verified = verify_initial(&initial).unwrap();
    assert_eq!(verified.format_version(), 2);
    let viewer = ViewerCase::open(verified);
    assert_eq!(viewer.format_version(), 2);
    let visible = viewer.visible_lines();
    assert_eq!(visible.len(), 16);
    let revealed: Vec<_> = visible
        .iter()
        .filter_map(|line| match line {
            VisibleLine::Revealed {
                position,
                alias,
                text,
            } => Some((*position, alias.as_str(), text.as_str())),
            VisibleLine::Private { .. } => None,
        })
        .collect();
    assert_eq!(revealed, [(first + 2, "A", "MENSAJE_REVELADO_SINTETICO")]);
}

/// Una petición sobre relleno es válida para el visor, que no lo distingue,
/// y la fuente solo puede descartarla: ni archivo ni cambio de estado. El
/// relleno puede ser la primera posición del recibo o la última, la que
/// coincide con su número de posiciones.
#[test]
fn v2_filler_request_is_discarded_by_the_source_without_a_trace() {
    for (offset, expected_filler) in [(0, 16), (MIDDLE, 1), (13, 1)] {
        let (Padded { source, filler, .. }, mut viewer, _) = opened_at(offset);
        assert_eq!(filler, expected_filler);
        let request = viewer.make_request(filler, &mut TestEntropy).unwrap();
        let before = source.snapshot().unwrap();
        let revision = source.revision();
        let (result, events) = capture(|| source.preview_request_now(&request).map(|_| ()));
        assert_eq!(result, Err(Error::Filler), "{offset}");
        assert_eq!(named(&events, "request.rejected")[0]["reason"], "filler");
        assert_eq!(*source.snapshot().unwrap(), *before);
        assert_eq!(source.revision(), revision);
    }
}

/// Petición de una posición real, como en la v1.
#[test]
fn v2_request_keeps_version_one_and_its_preview_accumulates_positions() {
    let (Padded { source, first, .. }, mut viewer, _) = opened();
    let request = viewer.make_request(first + 1, &mut TestEntropy).unwrap();
    let envelope: Value = serde_json::from_slice(&request).unwrap();
    assert_eq!(envelope["v"], 1, "la petición no tiene versión 2");
    let preview = source.preview_request_now(&request).unwrap();
    assert_eq!(preview.cumulative(), &[first + 1, first + 2]);
    assert!(!preview.all_visible());
}

#[test]
fn v2_grant_keeps_the_receipt_literally() {
    let (_, _, initial, grant) = granted();
    let (_, receipt) = signed(&initial);
    let receipt = &receipt;
    let (delivery, receipt_again) = signed(&grant);
    assert_eq!(delivery["v"], 2);
    assert_eq!(
        receipt_again, *receipt,
        "el recibo se conserva literalmente"
    );
}

#[test]
fn v2_grant_is_incorporated_once() {
    let (_, mut viewer, _, grant) = granted();
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
}

/// El último mensaje real exige la confirmación de exposición total,
/// aunque el destinatario siga viendo posiciones privadas.
#[test]
fn v2_last_real_message_requires_full_consent() {
    let (mut padded, mut viewer, _, grant) = granted();
    viewer.incorporate(&grant).unwrap();
    let source = &mut padded.source;
    let request = viewer.make_request(padded.first, &mut TestEntropy).unwrap();
    let preview = source.preview_request_now(&request).unwrap();
    assert!(preview.all_visible());
    assert!(matches!(
        source.decide_now(preview, APPROVE),
        Err(Error::ConsentRequired)
    ));
}

#[test]
fn v2_full_consent_reveals_the_three_real_messages_and_no_filler() {
    let (Padded { first, .. }, viewer) = all_revealed();
    let revealed: Vec<_> = viewer
        .visible_lines()
        .iter()
        .filter_map(|l| match l {
            VisibleLine::Revealed { position, .. } => Some(*position),
            VisibleLine::Private { .. } => None,
        })
        .collect();
    assert_eq!(revealed, [first, first + 1, first + 2]);
}

/// Restaurar repite toda la verificación y recupera el desplazamiento.
#[test]
fn v2_restored_source_recovers_the_offset_and_what_it_authorized() {
    let (Padded { source, first, .. }, _) = all_revealed();
    let restored = SourceCase::restore(&source.snapshot().unwrap()).unwrap();
    assert_eq!(restored.format_version(), 2);
    assert_eq!(restored.first_position(), first);
    assert_eq!(restored.receipt_positions(), 16);
    assert!(restored.private_lines() == source.private_lines());
    assert_eq!(restored.authorized(), [first, first + 1, first + 2]);
}

#[test]
fn v2_restored_viewer_sees_the_same_lines() {
    let (_, viewer) = all_revealed();
    let restored = ViewerCase::restore(&viewer.snapshot().unwrap()).unwrap();
    assert_eq!(restored.format_version(), 2);
    assert!(restored.visible_lines() == viewer.visible_lines());
}
