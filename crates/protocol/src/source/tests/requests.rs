//! Peticiones y ampliaciones: repetir, cancelar, reactivar, duplicar y reutilizar.
use super::*;
use crate::test_support::TestEntropy;

/// V15: pedir dos veces la misma posición es la misma petición.
#[test]
fn request_repeated_is_the_same_request() {
    let (_, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    assert_eq!(viewer.make_request(2, &mut TestEntropy).unwrap(), request);
}

/// Una ampliación recién firmada dice a qué petición responde; la entrega
/// inicial no responde a ninguna.
#[test]
fn signed_grant_names_its_request_and_the_initial_delivery_names_none() {
    let mut source = source(3);
    let preview = source.preview_initial_now(&[3]).unwrap();
    let initial = source.approve(preview, false, Instant::now()).unwrap();
    assert_eq!(initial.request_id, None);
    let mut viewer = ViewerCase::open(verify_initial(&initial.bytes).unwrap());
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let preview = source.preview_request_now(&request).unwrap();
    let grant = source.approve(preview, false, Instant::now()).unwrap();
    assert_eq!(grant.request_id, Some(request_id(&request)));
    assert_eq!(viewer.incorporate(&grant.bytes), Ok(ImportResult::Applied));
}

/// V17: la fuente ve lo que quedaría a la vista en total.
#[test]
fn request_preview_shows_the_cumulative_positions() {
    let (source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let preview = source.preview_request_now(&request).unwrap();
    assert_eq!(preview.cumulative(), &[2, 3]);
}

/// Lector que canceló su petición del 2 después de que la fuente la concediera.
fn cancelled_after_grant() -> (ViewerCase, Vec<u8>, Vec<u8>) {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant = grant_of(&mut source, &request, APPROVE);
    viewer.cancel_request(2).unwrap();
    (viewer, request, grant)
}

/// V15: una ampliación no satisface una petición cancelada, ni se pide de nuevo.
#[test]
fn grant_of_a_cancelled_request_is_rejected() {
    let (mut viewer, _, grant) = cancelled_after_grant();
    assert_eq!(viewer.incorporate(&grant), Err(Error::RequestMismatch));
    assert_eq!(
        viewer.make_request(2, &mut TestEntropy),
        Err(Error::RequestMismatch)
    );
}

/// V15: reactivada, es la misma petición y acepta el mismo archivo.
#[test]
fn reactivated_request_keeps_its_id_and_accepts_the_same_grant() {
    let (mut viewer, request, grant) = cancelled_after_grant();
    viewer.reactivate_request(2).unwrap();
    assert_eq!(viewer.make_request(2, &mut TestEntropy).unwrap(), request);
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
}

/// Incorporar dos veces la misma ampliación no cambia nada la segunda, y lo
/// que no se pidió sigue privado.
#[test]
fn grant_incorporated_twice_changes_nothing_the_second_time() {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant = grant_of(&mut source, &request, APPROVE);
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    let once = viewer.snapshot().unwrap();
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
    assert_eq!(*viewer.snapshot().unwrap(), *once);
    assert!(matches!(
        viewer.visible_lines()[0],
        VisibleLine::Private { .. }
    ));
}

/// Una ampliación emitida se puede exportar otra vez por su petición.
#[test]
fn grant_can_be_exported_again_by_its_request() {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant = grant_of(&mut source, &request, APPROVE);
    assert_eq!(
        source.retry_export(Some(&request_id(&request))).unwrap(),
        grant
    );
}

/// Fuente que denegó la petición del 1, esa petición y la misma con otra posición.
fn denied_request() -> (SourceCase, Vec<u8>, Vec<u8>) {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(1, &mut TestEntropy).unwrap();
    source
        .decide_now(
            source.preview_request_now(&request).unwrap(),
            Decision::Deny,
        )
        .unwrap();
    let mut changed: Value = serde_json::from_slice(&request).unwrap();
    changed["slot"] = json!(2);
    (source, request, serde_json::to_vec(&changed).unwrap())
}

#[test]
fn v14_request_id_cannot_be_reused_for_another_position() {
    let (source, _, changed) = denied_request();
    assert!(matches!(
        source.preview_request_now(&changed),
        Err(Error::RequestMismatch)
    ));
}

#[test]
fn v14_denial_is_remembered_after_restoring_the_source() {
    let (source, request, _) = denied_request();
    let source = SourceCase::restore(&source.snapshot().unwrap()).unwrap();
    assert!(
        source
            .preview_request_now(&request)
            .unwrap()
            .previously_denied()
    );
}

#[test]
fn v14_request_id_cannot_be_reused_after_restoring_the_source() {
    let (source, _, changed) = denied_request();
    let source = SourceCase::restore(&source.snapshot().unwrap()).unwrap();
    assert!(matches!(
        source.preview_request_now(&changed),
        Err(Error::RequestMismatch)
    ));
}

/// Lector con el 3 entregado y las ampliaciones del 1 y del 2 concedidas en
/// ese orden inverso. Devuelve además la entrega inicial, las ampliaciones
/// del 1 y del 2 y la petición del 2.
fn two_grants() -> (SourceCase, ViewerCase, [Vec<u8>; 4]) {
    let (mut source, mut viewer, initial) = delivered(3, &[3]);
    let request_one = viewer.make_request(1, &mut TestEntropy).unwrap();
    let request_two = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant_two = grant_of(&mut source, &request_two, APPROVE);
    let grant_one = grant_of(&mut source, &request_one, APPROVE_ALL);
    let files = [initial, grant_one, grant_two, request_two];
    (source, viewer, files)
}

/// V16: las ampliaciones se incorporan en cualquier orden.
#[test]
fn grants_are_incorporated_in_any_order() {
    let (_, mut viewer, [_, grant_one, grant_two, _]) = two_grants();
    assert_eq!(viewer.incorporate(&grant_one), Ok(ImportResult::Applied));
    assert_eq!(viewer.incorporate(&grant_two), Ok(ImportResult::Applied));
    assert!(
        viewer
            .visible_lines()
            .iter()
            .all(|line| matches!(line, VisibleLine::Revealed { .. }))
    );
}

/// V10: una entrega que usa la petición de otra posición se rechaza sin
/// cambiar lo que el lector tiene.
#[test]
fn delivery_reusing_the_request_of_another_position_changes_nothing() {
    let (source, mut viewer, [_, _, _, request_two]) = two_grants();
    // Las dos peticiones siguen pendientes y sus posiciones privadas: una
    // entrega que entrase cambiaría el expediente.
    let before = viewer.snapshot().unwrap();
    // La fuente no firma por la vía pública una posición como respuesta a
    // la petición de otra: se firma por dentro.
    let conflict = source
        .delivery(&[1], Some(&request_id(&request_two)))
        .unwrap();
    assert_eq!(viewer.incorporate(&conflict), Err(Error::RequestMismatch));
    assert_eq!(*viewer.snapshot().unwrap(), *before);
}

/// De quién es la petición se mira antes que lo que pide: la de otro recibo
/// lo es aunque además pida una posición que aquí es relleno o que aquí ya
/// está a la vista.
#[test]
fn request_of_another_receipt_is_a_conflict_whatever_it_asks_for() {
    let conflict = |source: &SourceCase, request: &[u8]| {
        let (result, events) = capture(|| source.preview_request_now(request).map(|_| ()));
        assert_eq!(result, Err(Error::ReceiptConflict));
        let rejected = named(&events, "request.rejected");
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0]["reason"], "receipt");
    };
    // Aquí la posición 3 ya está a la vista; allí sigue privada y se pide.
    let (source, _, _) = delivered(3, &[3]);
    let (_, mut stranger, _) = delivered(3, &[1]);
    let request = stranger.make_request(3, &mut TestEntropy).unwrap();
    conflict(&source, &request);
    // Aquí la posición 7 es relleno; allí lleva un mensaje privado.
    let mut padded = source_v2(3, 0);
    issue_initial(&mut padded, &[3]);
    let mut other = source_v2(3, 5);
    let initial = issue_initial(&mut other, &[8]);
    let mut stranger = ViewerCase::open(verify_initial(&initial).unwrap());
    let request = stranger.make_request(7, &mut TestEntropy).unwrap();
    conflict(&padded, &request);
}
