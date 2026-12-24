//! Formato v2 con archivos y dos almacenes reales: el relleno sobrevive a un reinicio.
use super::vaults::TwoVaults;
use super::*;
use sealedlines_protocol::test_support::TestEntropy;

/// Borrador v2 del tramo de ejemplo.
fn padded_source() -> SourceCase {
    let mut session = ImportSession::parse(include_bytes!(
        "../../../../../examples/whatsapp/android.txt"
    ))
    .unwrap();
    let review = session.review_range(2, 4).unwrap();
    SourceCase::new_v2(
        session
            .accept(&review, sealedlines_protocol::test_support::ALL_CONFIRMED)
            .unwrap(),
        "Destino ficticio".into(),
        &mut TestEntropy,
    )
    .unwrap()
}

/// Entrega v2 recibida por el lector.
struct PaddedDelivery {
    vaults: TwoVaults,
    id: String,
    /// Posición del primer mensaje real dentro del recibo.
    first: u16,
    /// Una posición de relleno.
    filler: u16,
}

/// Emite el tercer mensaje del tramo y el lector abre la entrega.
fn padded_delivery() -> PaddedDelivery {
    let mut vaults = TwoVaults::create();
    let draft = padded_source();
    let first = draft.first_position();
    let filler = if first > 1 { 1 } else { 16 };
    let id = vaults.deliver(draft, &[first + 2]);
    vaults.receive();
    PaddedDelivery {
        vaults,
        id,
        first,
        filler,
    }
}

/// La entrega v2 con dos peticiones escritas —el segundo mensaje en
/// `request.slines` y un relleno en `filler.slines`— y los almacenes
/// reabiertos después. Devuelve almacenes, recibo y primera posición real.
fn requested_and_restarted() -> (TwoVaults, String, u16) {
    let PaddedDelivery {
        mut vaults,
        id,
        first,
        filler,
    } = padded_delivery();
    for (position, name) in [(first + 1, "request.slines"), (filler, "filler.slines")] {
        let path = vaults.path(name);
        make_request(&mut vaults.viewer, &id, position, Some(Output::File(&path))).unwrap();
    }
    (vaults.restart(), id, first)
}

/// La fuente concede la petición del mensaje en `grant.slines` y el lector
/// la incorpora.
fn grant_the_message(vaults: &mut TwoVaults, id: &str) {
    let case = vaults.source.load_source(id).unwrap();
    let preview = case
        .preview_request_now(&read_exchange(&vaults.path("request.slines")).unwrap())
        .unwrap();
    let grant_path = vaults.path("grant.slines");
    decide_request(
        &mut vaults.source,
        id,
        preview,
        APPROVE,
        Some(Output::File(&grant_path)),
    )
    .unwrap();
    accept_grant(&mut vaults.viewer, id, &read_exchange(&grant_path).unwrap()).unwrap();
}

#[test]
fn v2_requests_for_a_message_and_for_a_filler_are_both_written() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let PaddedDelivery {
        mut vaults,
        id,
        first,
        filler,
    } = padded_delivery();
    let request_path = vaults.path("request.slines");
    let filler_path = vaults.path("filler.slines");
    for (position, path) in [(first + 1, &request_path), (filler, &filler_path)] {
        assert!(matches!(
            make_request(&mut vaults.viewer, &id, position, Some(Output::File(path))).unwrap(),
            ExportResult::Written { .. }
        ));
    }
}

#[test]
fn v2_source_case_after_restart_keeps_version_first_position_and_size() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (vaults, id, first) = requested_and_restarted();
    let case = vaults.source.load_source(&id).unwrap();
    assert_eq!(case.format_version(), 2);
    assert_eq!(case.first_position(), first);
    assert_eq!(case.receipt_positions(), 16);
}

/// El relleno pedido se descarta sin archivo.
#[test]
fn v2_request_for_a_filler_is_refused_after_restart() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (vaults, id, _) = requested_and_restarted();
    let case = vaults.source.load_source(&id).unwrap();
    assert!(matches!(
        case.preview_request_now(&read_exchange(&vaults.path("filler.slines")).unwrap()),
        Err(Error::Filler)
    ));
}

/// El mensaje real se concede.
#[test]
fn v2_request_for_a_message_is_granted_and_applied_after_restart() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (mut vaults, id, _) = requested_and_restarted();
    let id = id.as_str();
    let case = vaults.source.load_source(id).unwrap();
    let preview = case
        .preview_request_now(&read_exchange(&vaults.path("request.slines")).unwrap())
        .unwrap();
    let grant_path = vaults.path("grant.slines");
    assert!(matches!(
        decide_request(
            &mut vaults.source,
            id,
            preview,
            APPROVE,
            Some(Output::File(&grant_path)),
        )
        .unwrap(),
        ExportResult::Written { .. }
    ));
    assert_eq!(
        accept_grant(&mut vaults.viewer, id, &read_exchange(&grant_path).unwrap()).unwrap(),
        ImportResult::Applied
    );
}

#[test]
fn v2_viewer_case_after_the_grant_shows_only_the_two_messages_among_sixteen_lines() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (mut vaults, id, first) = requested_and_restarted();
    grant_the_message(&mut vaults, &id);
    let viewer = vaults.viewer.load_viewer(&id).unwrap();
    assert_eq!(viewer.format_version(), 2);
    let lines = viewer.visible_lines();
    assert_eq!(lines.len(), 16);
    let shown: Vec<_> = lines
        .iter()
        .filter_map(|line| match line {
            sealedlines_protocol::VisibleLine::Revealed { position, .. } => Some(*position),
            sealedlines_protocol::VisibleLine::Private { .. } => None,
        })
        .collect();
    assert_eq!(shown, [first + 1, first + 2]);
}
