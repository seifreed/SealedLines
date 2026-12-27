//! Vista previa y decisión de la fuente: qué se enseña, qué caduca y qué exige confirmación.
use super::*;
use crate::test_support::TestEntropy;
use std::time::Duration;

/// Lo que vale una vista previa, escrito aquí con su número: dos minutos. La
/// prueba no lo toma de la constante que comprueba.
const LIFETIME: Duration = Duration::from_secs(120);

/// V07: la vista previa enseña como privado lo que no se entrega.
#[test]
fn initial_preview_shows_as_private_what_is_not_delivered() {
    let source = source(3);
    let preview = source.preview_initial_now(&[3]).unwrap();
    assert!(matches!(
        preview.output()[0],
        VisibleLine::Private { position: 1 }
    ));
}

/// V19: la entrega emitida se puede exportar otra vez tal cual.
#[test]
fn initial_delivery_can_be_exported_again_with_the_same_bytes() {
    let mut source = source(3);
    let preview = source.preview_initial_now(&[3]).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    assert_eq!(source.retry_export(None).unwrap(), initial);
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
    let request = viewer.make_request(1, &mut TestEntropy).unwrap();
    let preview = source.preview_request_now(&request).unwrap();
    assert!(!preview.previously_denied());
    assert_eq!(source.decide_now(preview, Decision::Deny), Ok(None));
    // Nada firmado: no hay ampliación de esa petición que volver a sacar.
    assert_eq!(stored(&source)["grants"], json!({}));
    assert_eq!(
        source.retry_export(Some(&request_id(&request))),
        Err(Error::RequestMismatch)
    );
    assert!(
        source
            .preview_request_now(&request)
            .unwrap()
            .previously_denied()
    );
}

/// La negativa es de la posición que se pidió: la petición de otra posición
/// no la arrastra.
#[test]
fn denial_is_remembered_for_the_position_that_was_asked_and_no_other() {
    let (mut source, mut viewer, _) = delivered(3, &[3]);
    let first = viewer.make_request(1, &mut TestEntropy).unwrap();
    let second = viewer.make_request(2, &mut TestEntropy).unwrap();
    let preview = source.preview_request_now(&second).unwrap();
    assert_eq!(source.decide_now(preview, Decision::Deny), Ok(None));
    let denied_before = |request: &[u8]| {
        source
            .preview_request_now(request)
            .unwrap()
            .previously_denied()
    };
    assert!(denied_before(&second));
    assert!(!denied_before(&first));
}

/// V17: dejar todo el tramo a la vista exige confirmarlo expresamente.
#[test]
fn revealing_the_whole_span_requires_explicit_consent() {
    let (mut source, mut viewer, _) = delivered(2, &[2]);
    let request = viewer.make_request(1, &mut TestEntropy).unwrap();
    let preview = source.preview_request_now(&request).unwrap();
    assert!(preview.all_visible());
    assert!(matches!(
        source.decide_now(preview, APPROVE),
        Err(Error::ConsentRequired)
    ));
}

/// V17: con la confirmación, el lector acaba viendo todo el tramo.
#[test]
fn whole_span_granted_with_explicit_consent_is_all_revealed() {
    let (mut source, mut viewer, _) = delivered(2, &[2]);
    let request = viewer.make_request(1, &mut TestEntropy).unwrap();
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
    viewer.make_request(1, &mut TestEntropy).unwrap();
    // La hora llega por parámetro, la misma al enseñar y al decidir: la
    // vista vence en el instante exacto en que se cumple su plazo.
    let shown = Instant::now();
    let preview = source
        .preview_request(&viewer.requested(1).unwrap(), shown)
        .unwrap();
    let expiry = shown + LIFETIME;
    assert_eq!(
        source.approve(preview, true, expiry),
        Err(Error::StalePreview)
    );
}

/// La frescura se mira antes que el consentimiento: una vista caducada que
/// además dejaría todo a la vista sin confirmarlo es una vista caducada. A
/// quien decide se le pide revisarla de nuevo, no una confirmación sobre algo
/// que ya no vale.
#[test]
fn expired_preview_without_the_consent_it_needs_is_stale_first() {
    let (mut source, mut viewer, _) = delivered(2, &[2]);
    viewer.make_request(1, &mut TestEntropy).unwrap();
    let shown = Instant::now();
    let preview = source
        .preview_request(&viewer.requested(1).unwrap(), shown)
        .unwrap();
    assert!(preview.all_visible());
    let (result, events) = capture(|| source.approve(preview, false, shown + LIFETIME));
    assert_eq!(result, Err(Error::StalePreview));
    assert_eq!(named(&events, "consent.stale_preview").len(), 1);
    assert!(named(&events, "consent.required").is_empty());
}

/// Un instante antes de vencer, la vista todavía se firma.
#[test]
fn preview_is_still_signed_just_before_it_expires() {
    let (mut source, mut viewer, _) = delivered(2, &[2]);
    viewer.make_request(1, &mut TestEntropy).unwrap();
    let shown = Instant::now();
    let preview = source
        .preview_request(&viewer.requested(1).unwrap(), shown)
        .unwrap();
    let last_moment = shown + LIFETIME - Duration::from_nanos(1);
    let grant = source.approve(preview, true, last_moment).unwrap();
    assert_eq!(viewer.incorporate(&grant.bytes), Ok(ImportResult::Applied));
}

#[test]
fn v11_empty_selection_is_not_previewed() {
    let source = source(256);
    assert_eq!(source.preview_initial_now(&[]).err(), Some(Error::Draft));
}

#[test]
fn v11_nonconsecutive_selection_is_delivered_exactly() {
    let mut source = source(256);
    let preview = source.preview_initial_now(&[1, 128, 256]).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    assert_eq!(
        verify_initial(&initial).unwrap().positions(),
        vec![1, 128, 256]
    );
}

#[test]
fn v11_all_256_positions_are_delivered() {
    let all: Vec<u16> = (1..=256).collect();
    let bytes = issue_initial(&mut super::source(256), &all);
    assert_eq!(verify_initial(&bytes).unwrap().positions(), all);
}

/// Negar con una vista que ya no vale no anota nada: ni la negativa, ni el
/// historial, ni un cambio de revisión. Vale igual que para conceder.
#[test]
fn denying_with_a_stale_preview_is_refused_and_remembers_nothing() {
    let (mut source, mut viewer, _) = delivered(4, &[4]);
    let stale = viewer.make_request(2, &mut TestEntropy).unwrap();
    let stale = source.preview_request_now(&stale).unwrap();
    // Otra decisión cambia el expediente después de pedir la vista.
    let other = viewer.make_request(3, &mut TestEntropy).unwrap();
    grant_of(&mut source, &other, APPROVE);
    let (revision, before) = (source.revision(), stored(&source));
    let (result, events) = capture(|| source.decide_now(stale, Decision::Deny));
    assert_eq!(result, Err(Error::StalePreview));
    let warned = named(&events, "consent.stale_preview");
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0]["level"], "WARN");
    assert_eq!(warned[0]["reason"], "revision");
    let after = stored(&source);
    assert_eq!(after["denied"], json!([]));
    assert_eq!(after["request_history"], before["request_history"]);
    assert_eq!(after, before);
    assert_eq!(source.revision(), revision);
}

/// Negar la vista de una entrega inicial no deja ninguna posición negada ni
/// historial de peticiones: solo cambia la revisión, y la vista ya no vale.
#[test]
fn denying_an_initial_preview_records_no_denied_position() {
    let mut source = source(3);
    let preview = source.preview_initial_now(&[3]).unwrap();
    assert_eq!(source.decide_now(preview, Decision::Deny), Ok(None));
    assert!(source.authorized().is_empty());
    assert_eq!(source.revision(), 1);
    // La entrega inicial se puede seguir emitiendo con una vista nueva.
    let again = source.preview_initial_now(&[3]).unwrap();
    assert!(source.decide_now(again, APPROVE).unwrap().is_some());
    // Emitida, el expediente ya tiene instantánea, y en ella no consta
    // ninguna negativa ni historial: la negativa no dejó ninguno.
    assert_eq!(source.authorized(), [3]);
    let stored = stored(&source);
    assert_eq!(stored["denied"], json!([]));
    assert_eq!(stored["request_history"], json!({}));
    assert_eq!(stored["revision"], 2);
}
