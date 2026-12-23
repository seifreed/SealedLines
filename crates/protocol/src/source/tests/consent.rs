//! Vista previa, decisión de la fuente, peticiones y ampliaciones.
use super::*;

/// Fuente de `n` mensajes con la entrega inicial de `slots` ya emitida, el
/// lector que la abrió y los bytes de esa entrega.
fn delivered(n: u16, slots: &[u16]) -> (SourceCase, ViewerCase, Vec<u8>) {
    let mut source = source(n);
    let preview = source.preview_initial_now(slots).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    let viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    (source, viewer, initial)
}

/// La fuente concede la petición con la decisión dada.
fn grant_of(source: &mut SourceCase, request: &[u8], decision: Decision) -> Vec<u8> {
    let preview = source.preview_request_now(request).unwrap();
    source.decide_now(preview, decision).unwrap().unwrap()
}

/// Identificador de una petición, tal como viaja en su sobre.
fn request_id(request: &[u8]) -> String {
    let envelope: Value = serde_json::from_slice(request).unwrap();
    envelope["requestId"].as_str().unwrap().to_owned()
}

/// V07: la vista previa enseña como privado lo que no se entrega, y la
/// entrega emitida se puede exportar otra vez tal cual.
#[test]
fn initial_preview_hides_the_rest_and_the_delivery_can_be_exported_again() {
    let mut source = source(3);
    let preview = source.preview_initial_now(&[3]).unwrap();
    assert!(matches!(
        preview.output()[0],
        VisibleLine::Private { position: 1 }
    ));
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    assert_eq!(source.retry_export(None).unwrap(), initial);
}

/// V11: pedir dos veces la misma posición es la misma petición, y la fuente
/// ve lo que quedaría a la vista en total.
#[test]
fn request_repeated_is_the_same_request() {
    let (source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2).unwrap();
    assert_eq!(viewer.make_request(2).unwrap(), request);
    let preview = source.preview_request_now(&request).unwrap();
    assert_eq!(preview.cumulative(), &[2, 3]);
}

/// V15: una ampliación no satisface una petición cancelada; reactivada, sí.
#[test]
fn grant_of_a_cancelled_request_is_rejected_until_it_is_reactivated() {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2).unwrap();
    let grant = grant_of(&mut source, &request, APPROVE);
    viewer.cancel_request(2).unwrap();
    assert_eq!(viewer.incorporate(&grant), Err(Error::RequestMismatch));
    assert_eq!(viewer.make_request(2), Err(Error::RequestMismatch));
    viewer.reactivate_request(2).unwrap();
    assert_eq!(viewer.make_request(2).unwrap(), request);
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
}

/// Incorporar dos veces la misma ampliación no cambia nada la segunda, y lo
/// que no se pidió sigue privado.
#[test]
fn grant_incorporated_twice_changes_nothing_the_second_time() {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2).unwrap();
    let grant = grant_of(&mut source, &request, APPROVE);
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
    assert!(matches!(
        viewer.visible_lines()[0],
        VisibleLine::Private { .. }
    ));
}

/// Una ampliación emitida se puede exportar otra vez por su petición.
#[test]
fn grant_can_be_exported_again_by_its_request() {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let request = viewer.make_request(2).unwrap();
    let grant = grant_of(&mut source, &request, APPROVE);
    assert_eq!(
        source.retry_export(Some(&request_id(&request))).unwrap(),
        grant
    );
}

/// Dos emisiones del mismo tramo no comparten recibo, clave ni sales.
#[test]
fn issuances_of_the_same_span_share_no_receipt_key_or_salt() {
    let (first, second) = (source(3), source(3));
    assert_ne!(first.receipt_id, second.receipt_id);
    assert_ne!(first.key, second.key);
    assert_ne!(
        first.full.disclosures[0].salt,
        second.full.disclosures[0].salt
    );
}

/// V18: una vista previa anterior a otra decisión ya no vale.
#[test]
fn preview_from_before_another_decision_is_stale() {
    let mut source = source(2);
    let stale = source.preview_initial_now(&[1]).unwrap();
    let fresh = source.preview_initial_now(&[2]).unwrap();
    source.decide_now(fresh, APPROVE).unwrap();
    assert!(matches!(
        source.decide_now(stale, APPROVE),
        Err(Error::StalePreview)
    ));
}

/// V14: denegar no emite nada y la fuente lo recuerda al volver a verla.
#[test]
fn denying_a_request_issues_nothing_and_is_remembered() {
    let (mut source, mut viewer, _) = delivered(2, &[2]);
    let request = viewer.make_request(1).unwrap();
    let preview = source.preview_request_now(&request).unwrap();
    assert!(!preview.previously_denied());
    assert_eq!(source.decide_now(preview, Decision::Deny), Ok(None));
    assert!(
        source
            .preview_request_now(&request)
            .unwrap()
            .previously_denied()
    );
}

/// V17: dejar todo el tramo a la vista exige confirmarlo expresamente.
#[test]
fn revealing_the_whole_span_requires_explicit_consent() {
    let (mut source, mut viewer, _) = delivered(2, &[2]);
    let request = viewer.make_request(1).unwrap();
    let preview = source.preview_request_now(&request).unwrap();
    assert!(preview.all_visible());
    assert!(matches!(
        source.decide_now(preview, APPROVE),
        Err(Error::ConsentRequired)
    ));
    let grant = grant_of(&mut source, &request, APPROVE_ALL);
    viewer.incorporate(&grant).unwrap();
    assert!(
        viewer
            .visible_lines()
            .iter()
            .all(|line| matches!(line, VisibleLine::Revealed { .. }))
    );
}

/// V18: una vista previa caducada no se firma ni con la confirmación.
#[test]
fn expired_preview_is_stale_even_with_full_consent() {
    let (mut source, mut viewer, _) = delivered(2, &[2]);
    let request = viewer.make_request(1).unwrap();
    let mut expired = source.preview_request_now(&request).unwrap();
    expired.expires = Instant::now();
    assert!(matches!(
        source.decide_now(expired, APPROVE_ALL),
        Err(Error::StalePreview)
    ));
}

#[test]
fn v11_256_positions_and_nonconsecutive_selection() {
    let mut source = source(256);
    assert!(source.preview_initial_now(&[]).is_err());
    let preview = source.preview_initial_now(&[1, 128, 256]).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    assert_eq!(
        verify_initial(&initial).unwrap().positions(),
        vec![1, 128, 256]
    );
    let source = super::source(256);
    let bytes = source
        .delivery(&(1..=256).collect::<Vec<_>>(), None)
        .unwrap();
    assert_eq!(verify_initial(&bytes).unwrap().positions().len(), 256);
}

#[test]
fn v14_request_id_cannot_be_reused_for_another_position() {
    let mut source = source(3);
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(1).unwrap();
    source
        .decide_now(
            source.preview_request_now(&request).unwrap(),
            Decision::Deny,
        )
        .unwrap();
    let mut changed: Value = serde_json::from_slice(&request).unwrap();
    changed["slot"] = json!(2);
    assert!(matches!(
        source.preview_request_now(&serde_json::to_vec(&changed).unwrap()),
        Err(Error::RequestMismatch)
    ));
    let source = SourceCase::restore(&source.snapshot().unwrap()).unwrap();
    assert!(
        source
            .preview_request_now(&request)
            .unwrap()
            .previously_denied()
    );
    assert!(matches!(
        source.preview_request_now(&serde_json::to_vec(&changed).unwrap()),
        Err(Error::RequestMismatch)
    ));
}

/// Lector con el 3 entregado y las ampliaciones del 1 y del 2 concedidas en
/// ese orden inverso. Devuelve además la entrega inicial, la ampliación del
/// 2 y su petición.
fn two_grants() -> (SourceCase, ViewerCase, [Vec<u8>; 4]) {
    let (mut source, mut viewer, initial) = delivered(3, &[3]);
    let request_one = viewer.make_request(1).unwrap();
    let request_two = viewer.make_request(2).unwrap();
    let grant_two = grant_of(&mut source, &request_two, APPROVE);
    let grant_one = grant_of(&mut source, &request_one, APPROVE_ALL);
    let files = [initial, grant_one, grant_two, request_two];
    (source, viewer, files)
}

/// V10: las ampliaciones se incorporan en cualquier orden.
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

/// V16: una entrega que usa la petición de otra posición se rechaza sin
/// cambiar lo que el lector tiene.
#[test]
fn delivery_reusing_the_request_of_another_position_changes_nothing() {
    let (source, mut viewer, [_, grant_one, grant_two, request_two]) = two_grants();
    viewer.incorporate(&grant_one).unwrap();
    viewer.incorporate(&grant_two).unwrap();
    let before = viewer.visible_lines();
    let conflict = source
        .delivery(&[1], Some(&request_id(&request_two)))
        .unwrap();
    assert_eq!(viewer.incorporate(&conflict), Err(Error::RequestMismatch));
    assert!(viewer.visible_lines() == before);
}

/// V23: lo que viaja no lleva el texto privado, el rótulo del destinatario
/// ni la clave privada.
#[test]
fn deliveries_carry_no_private_text_label_or_private_key() {
    let (source, _, [initial, _, grant_two, _]) = two_grants();
    for bytes in [initial, grant_two] {
        let envelope = read_document(Document::Envelope, &bytes).unwrap();
        let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
        let delivery = read_document(Document::Delivery, &payload).unwrap();
        let sd = SdJwt::parse(delivery["presentation"].as_str().unwrap(), &Sha256Hasher).unwrap();
        let (_, payload) = read_compact(&sd.jws).unwrap();
        let decoded = String::from_utf8(payload).unwrap();
        assert!(!decoded.contains("MARCADOR_SINTETICO_001"));
        assert!(!decoded.contains(source.recipient_label()));
        assert!(
            sd.disclosures
                .iter()
                .all(|d| d.claim_value["text"] != "MARCADOR_SINTETICO_001")
        );
        assert_eq!(envelope.get("key").and_then(|k| k.get("d")), None);
    }
}

/// Un tramo, un rótulo o una selección que no sirven para emitir tienen su
/// propio rechazo, distinto del de un documento que incumple el perfil.
#[test]
fn issuance_unusable_draft_has_its_own_rejection() {
    let line = |text: &str| FrozenLine {
        alias: "A".into(),
        text: text.into(),
    };
    let label = || String::from("Destino de prueba");
    let refused = |lines: Vec<FrozenLine>, label: String| SourceCase::new_v2(lines, label).err();
    assert_eq!(refused(Vec::new(), label()), Some(Error::Draft));
    assert_eq!(
        refused(vec![line("Hola")], String::new()),
        Some(Error::Draft)
    );
    assert_eq!(
        refused(vec![line("Hola")], "x".repeat(65)),
        Some(Error::Draft)
    );
    assert_eq!(refused(vec![line("  ")], label()), Some(Error::Draft));
    let source = source(3);
    for slots in [&[][..], &[0], &[4], &[2, 1], &[1, 1]] {
        assert_eq!(
            source.preview_initial_now(slots).err(),
            Some(Error::Draft),
            "{slots:?}"
        );
    }
}
