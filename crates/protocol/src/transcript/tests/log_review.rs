//! Registro de la revisión: tramos, barreras y aceptación.
use super::*;

/// Eventos de revisar, marcar barreras y aceptar, con sus rechazos.
fn review_events() -> Vec<serde_json::Value> {
    let text: String = (0..27)
        .map(|n| format!("21/12/26, 9:15 - Persona {n}: Texto\n"))
        .collect();
    let ((), events) = capture(|| {
        let mut session = parse(&text);
        session.review_range(2, 4).unwrap();
        assert_eq!(session.review_range(0, 0).err(), Some(ImportError::Range));
        assert_eq!(
            session.review_range(1, 27).err(),
            Some(ImportError::Participants)
        );
        assert_eq!(session.mark_barrier(0), Err(ImportError::Range));
        session.mark_barrier(27).unwrap();
        let stale = session.review_range(1, 2).unwrap();
        session.mark_barrier(26).unwrap();
        assert_eq!(
            session
                .accept(&stale, crate::test_support::ALL_CONFIRMED)
                .err(),
            Some(ImportError::Review)
        );
        let mut session = parse(&text);
        let review = session.review_range(1, 2).unwrap();
        assert_eq!(
            session.accept(&review, WITHOUT_PARTICIPANTS).err(),
            Some(ImportError::Review)
        );
        let mut session = parse(&text);
        let review = session.review_range(1, 5).unwrap();
        session
            .accept(&review, crate::test_support::ALL_CONFIRMED)
            .unwrap();
    });
    events
}

#[test]
fn log_review_events_come_from_the_transcript_component() {
    let events = review_events();
    // Los submódulos del importador siguen emitiendo como `transcript`.
    assert!(events.iter().all(|e| e["component"] == "transcript"));
}

#[test]
fn log_reviewed_range_carries_only_counts_at_debug() {
    let events = review_events();
    let reviewed = named(&events, "import.range_reviewed");
    assert_eq!(reviewed[0]["level"], "DEBUG");
    assert_eq!(reviewed[0]["rows"], 3);
    assert_eq!(reviewed[0]["participants"], 3);
    assert_eq!(reviewed[0]["warnings"], 0);
}

#[test]
fn log_rejected_ranges_are_warnings_with_their_code() {
    let events = review_events();
    let codes: Vec<_> = named(&events, "import.range_rejected")
        .iter()
        .map(|e| (e["level"].clone(), e["error_code"].clone()))
        .collect();
    assert_eq!(
        serde_json::json!(codes),
        serde_json::json!([["WARN", "IMP_RANGE"], ["WARN", "IMP_PARTICIPANTS"]])
    );
}

#[test]
fn log_barrier_marks_and_their_rejection_are_reported() {
    let events = review_events();
    assert_eq!(
        named(&events, "import.barrier_rejected")[0]["error_code"],
        "IMP_RANGE"
    );
    assert_eq!(named(&events, "import.barrier_marked").len(), 2);
}

/// Cada tramo nuevo y cada barrera son una revisión más de la sesión, de una
/// en una: la que consta en el registro es la cuenta de esos cambios.
#[test]
fn log_revision_counts_each_change_of_the_session_once() {
    let events = review_events();
    let revisions = |name: &str| -> Vec<u64> {
        named(&events, name)
            .iter()
            .map(|event| event["revision"].as_u64().unwrap())
            .collect()
    };
    // Primera sesión: un tramo, otro que se rechaza por sus participantes
    // después de contarse, una barrera, otro tramo y otra barrera. Las otras
    // dos sesiones revisan un tramo cada una.
    assert_eq!(revisions("import.range_reviewed"), [1, 4, 1, 1]);
    assert_eq!(revisions("import.barrier_marked"), [3, 5]);
}

#[test]
fn log_rejected_acceptance_names_stale_review_or_missing_confirmation() {
    let events = review_events();
    let reasons: Vec<_> = named(&events, "import.accept_rejected")
        .iter()
        .map(|e| {
            assert_eq!(e["level"], "WARN");
            assert_eq!(e["error_code"], "IMP_REVIEW");
            e["reason"].clone()
        })
        .collect();
    assert_eq!(reasons, ["stale_review", "missing_confirmation"]);
}

#[test]
fn log_acceptance_is_one_info_event_with_the_row_count() {
    let events = review_events();
    let accepted = named(&events, "import.accepted");
    assert_eq!(accepted.len(), 1);
    assert_eq!(accepted[0]["level"], "INFO");
    assert_eq!(accepted[0]["rows"], 5);
}
