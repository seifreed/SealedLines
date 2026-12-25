//! Revisión: instantánea, confirmaciones, contrato fijo de las muestras y avisos.
use super::*;

#[test]
fn imp14_marking_a_barrier_after_reviewing_demands_a_new_review() {
    let mut session = parse(&lines(3));
    let review = session.review_range(1, 1).unwrap();
    session.mark_barrier(3).unwrap();
    assert!(matches!(
        session.accept(&review, crate::test_support::ALL_CONFIRMED),
        Err(ImportError::Review)
    ));
}

#[test]
fn imp14_review_without_every_confirmation_is_not_accepted() {
    let mut session = parse(&lines(1));
    let review = session.review_range(1, 1).unwrap();
    assert!(matches!(
        session.accept(&review, WITHOUT_PARTICIPANTS,),
        Err(ImportError::Review)
    ));
}

/// Las tres confirmaciones hacen falta: sin una cualquiera, el tramo no se
/// acepta.
#[test]
fn imp14_each_confirmation_is_needed_on_its_own() {
    use crate::test_support::ALL_CONFIRMED;
    let mut session = parse(&lines(1));
    let review = session.review_range(1, 1).unwrap();
    for missing in [
        Confirmations {
            boundaries: false,
            ..ALL_CONFIRMED
        },
        Confirmations {
            participants: false,
            ..ALL_CONFIRMED
        },
        Confirmations {
            warnings: false,
            ..ALL_CONFIRMED
        },
    ] {
        assert!(
            matches!(session.accept(&review, missing), Err(ImportError::Review)),
            "{missing:?}"
        );
    }
    assert!(session.accept(&review, ALL_CONFIRMED).is_ok());
}

/// Un aviso que traen varios mensajes del tramo consta una vez.
#[test]
fn review_lists_each_warning_once_however_many_rows_carry_it() {
    let mut session =
        parse("21/12/26, 9:15 - Iris: Uno\nsigue\n21/12/26, 9:16 - Iris: Dos\nsigue\n");
    let review = session.review_range(1, 2).unwrap();
    assert_eq!(review.warnings(), [Warning::Continuation]);
}

#[test]
fn imp14_session_reviews_what_it_parsed_after_the_source_bytes_change() {
    let mut bytes = lines(3).into_bytes();
    let mut session = ImportSession::parse(&bytes).unwrap();
    bytes.fill(b'X');
    let review = session.review_range(1, 1).unwrap();
    assert_eq!(review.rows()[0].text, "Texto ficticio");
}

#[test]
fn imp14_reviewing_other_bounds_invalidates_the_earlier_review() {
    let mut session = parse(&lines(3));
    let review = session.review_range(1, 1).unwrap();
    session.review_range(2, 2).unwrap();
    assert!(matches!(
        session.accept(&review, crate::test_support::ALL_CONFIRMED),
        Err(ImportError::Review)
    ));
}

#[test]
fn imp14_review_of_another_conversation_is_stale_even_at_the_same_revision() {
    let mut reviewed = parse(&lines(3));
    let review = reviewed.review_range(1, 1).unwrap();
    // Otro archivo, revisado las mismas veces: solo la sesión los distingue.
    let mut other = parse("21/12/26, 9:15 - Iris: Otro texto ficticio\n");
    let own = other.review_range(1, 1).unwrap();
    let (result, events) = capture(|| other.accept(&review, crate::test_support::ALL_CONFIRMED));
    assert!(matches!(result, Err(ImportError::Review)));
    let rejected = named(&events, "import.accept_rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["reason"], "stale_review");
    assert!(named(&events, "import.accepted").is_empty());
    // La suya, con la misma revisión, sí se acepta.
    let rows = other
        .accept(&own, crate::test_support::ALL_CONFIRMED)
        .unwrap();
    assert_eq!(rows[0].text, "Otro texto ficticio");
}

#[test]
fn imp14_reviewing_the_same_bounds_again_keeps_the_earlier_review() {
    let mut session = parse(&lines(3));
    let review = session.review_range(1, 2).unwrap();
    session.review_range(1, 2).unwrap();
    let rows = session
        .accept(&review, crate::test_support::ALL_CONFIRMED)
        .unwrap();
    assert_eq!(rows.len(), 2);
}

#[test]
fn imp_fixed_samples_match_their_expected_contract() {
    let expected: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../examples/whatsapp/esperado.json"
    ))
    .unwrap();
    for (name, bytes) in [
        ("android.txt", ANDROID),
        ("ios.txt", IOS),
        (
            "multilinea.txt",
            include_bytes!("../../../../../examples/whatsapp/multilinea.txt").as_slice(),
        ),
        (
            "barrera.txt",
            include_bytes!("../../../../../examples/whatsapp/barrera.txt").as_slice(),
        ),
        (
            "mezcla.txt",
            include_bytes!("../../../../../examples/whatsapp/mezcla.txt").as_slice(),
        ),
    ] {
        let contract = &expected[name];
        let actual = ImportSession::parse(bytes).and_then(|mut session| {
            session.review_range(
                usize::try_from(contract["range"][0].as_u64().unwrap_or(1)).unwrap(),
                usize::try_from(contract["range"][1].as_u64().unwrap_or(1)).unwrap(),
            )
        });
        match actual {
            Err(error) => assert_eq!(error.code(), contract["error"].as_str().unwrap()),
            Ok(review) => {
                let rows: Vec<_> = review
                    .rows()
                    .iter()
                    .map(|r| serde_json::json!({"alias":r.alias,"text":r.text}))
                    .collect();
                assert_eq!(serde_json::json!(rows), contract["rows"]);
            }
        }
    }
}

/// Dos etiquetas casi iguales, continuación, fecha ambigua y marcas invisibles.
fn reviewed_with_every_warning() -> RangeReview {
    let mut session = parse(
        "\u{200e}3/4/26, 9:15 - Álex: Parte: uno\n\u{200e}continuación\n3/4/26, 9:15 - A\u{301}lex: Otro",
    );
    session.set_date_order(DateOrder::DayMonth).unwrap();
    session.review_range(1, 2).unwrap()
}

#[test]
fn review_similar_labels_get_different_aliases() {
    let review = reviewed_with_every_warning();
    assert_eq!(review.rows()[0].alias, "A");
    assert_eq!(review.rows()[1].alias, "B");
}

#[test]
fn review_collects_every_warning_of_its_rows() {
    let review = reviewed_with_every_warning();
    for warning in [
        Warning::Continuation,
        Warning::AmbiguousDate,
        Warning::MultipleDelimiters,
        Warning::Invisible,
        Warning::SimilarLabels,
    ] {
        assert!(review.warnings().contains(&warning));
    }
}

#[test]
fn review_message_of_several_lines_is_a_continuation_only_once() {
    let session = parse("21/12/26, 9:15 - Iris: Primera\nsegunda\ntercera\n");
    let record = &session.records()[0];
    assert_eq!(record.text, "Primera\nsegunda\ntercera");
    assert_eq!(record.warnings, [Warning::Continuation]);
}

#[test]
fn review_keeps_invisible_characters_in_the_text() {
    let review = reviewed_with_every_warning();
    assert!(review.rows()[0].text.contains('\u{200e}'));
}
