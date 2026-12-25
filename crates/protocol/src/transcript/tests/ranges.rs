//! Tramos: extremos, tamaño, barreras y participantes.
use super::*;

/// Veintisiete personas distintas, una por mensaje.
fn twenty_seven_people() -> String {
    (0..27)
        .map(|n| format!("21/12/26, 9:15 - Persona {n}: Texto\n"))
        .collect()
}

#[test]
fn imp09_ranges_of_one_and_of_256_records_are_reviewed() {
    let mut session = parse(&lines(257));
    assert!(session.review_range(1, 1).is_ok());
    assert!(session.review_range(1, 256).is_ok());
}

#[test]
fn imp09_empty_inverted_oversized_and_outside_ranges_are_range_errors() {
    let mut session = parse(&lines(257));
    for (start, end) in [(0, 0), (2, 1), (1, 257), (258, 258)] {
        assert!(matches!(
            session.review_range(start, end),
            Err(ImportError::Range)
        ));
    }
}

#[test]
fn imp10_body_of_8192_utf8_bytes_is_reviewed() {
    assert!(
        parse(&format!("21/12/26, 9:15 - Iris: {}", "é".repeat(4096)))
            .review_range(1, 1)
            .is_ok()
    );
}

#[test]
fn imp10_body_of_8193_utf8_bytes_is_a_barrier() {
    assert!(matches!(
        parse(&format!("21/12/26, 9:15 - Iris: {}a", "é".repeat(4096))).review_range(1, 1),
        Err(ImportError::Barrier)
    ));
}

/// La muestra con una barrera en medio.
fn sample_with_a_barrier() -> ImportSession {
    ImportSession::parse(include_bytes!(
        "../../../../../examples/whatsapp/barrera.txt"
    ))
    .unwrap()
}

#[test]
fn imp11_range_crossing_a_barrier_is_rejected() {
    let mut session = sample_with_a_barrier();
    assert!(matches!(
        session.review_range(1, 3),
        Err(ImportError::Barrier)
    ));
}

#[test]
fn imp11_each_side_of_a_barrier_is_reviewed_alone() {
    let mut session = sample_with_a_barrier();
    assert!(session.review_range(1, 1).is_ok());
    assert!(session.review_range(3, 3).is_ok());
}

#[test]
fn imp12_twenty_six_participants_get_aliases_up_to_z() {
    let mut session = parse(&twenty_seven_people());
    assert_eq!(session.review_range(1, 26).unwrap().rows()[25].alias, "Z");
}

#[test]
fn imp12_twenty_seven_participants_are_a_participants_error() {
    let mut session = parse(&twenty_seven_people());
    assert!(matches!(
        session.review_range(1, 27),
        Err(ImportError::Participants)
    ));
}

/// Los extremos que anuncia la conversación son los que acepta la revisión.
#[test]
fn range_bounds_are_the_ones_review_accepts() {
    let mut session = parse(&lines(5));
    let (first, last) = session.range_bounds().unwrap();
    assert_eq!((first, last), (1, 5));
    assert!(session.review_range(first, first).is_ok());
    assert!(session.review_range(last, last).is_ok());
    assert!(session.review_range(first, last).is_ok());
    assert_eq!(
        session.review_range(first - 1, first).err(),
        Some(ImportError::Range)
    );
    assert_eq!(
        session.review_range(last, last + 1).err(),
        Some(ImportError::Range)
    );
}

/// Los extremos son registros que pueden entrar en un tramo: una barrera al
/// principio o al final queda fuera, y sin ningún registro apto no hay extremos.
#[test]
fn range_bounds_skip_leading_and_trailing_barriers() {
    let mut session = parse(&lines(5));
    session.mark_barrier(1).unwrap();
    session.mark_barrier(5).unwrap();
    assert_eq!(session.range_bounds(), Some((2, 4)));
    let (first, last) = session.range_bounds().unwrap();
    assert!(session.review_range(first, last).is_ok());
    // Rebasar un extremo es cruzar una barrera: la revisión lo rechaza.
    assert_eq!(
        session.review_range(first - 1, first).err(),
        Some(ImportError::Barrier)
    );
    assert_eq!(
        session.review_range(last, last + 1).err(),
        Some(ImportError::Barrier)
    );
    for record in 2..=4 {
        session.mark_barrier(record).unwrap();
    }
    assert_eq!(session.range_bounds(), None);
}

/// Dos etiquetas que solo se distinguen por un espacio en un extremo se leen
/// igual, esté el espacio en la que se ordena primero o en la otra: son dos
/// participantes y la revisión lo avisa.
#[test]
fn imp12_labels_differing_only_in_an_outer_space_are_warned_as_similar() {
    for padded in [" Iris", "Iris "] {
        let mut session = parse(&format!(
            "21/12/26, 9:15 - {padded}: Uno\n21/12/26, 9:16 - Iris: Dos"
        ));
        let labels: Vec<_> = session.records().iter().map(|r| r.label.clone()).collect();
        assert_eq!(labels, [Some(padded.to_owned()), Some("Iris".to_owned())]);
        let review = session.review_range(1, 2).unwrap();
        assert_eq!(review.rows()[1].alias, "B", "{padded:?}");
        assert!(
            review.warnings().contains(&Warning::SimilarLabels),
            "{padded:?}"
        );
    }
    // Dos etiquetas distintas no se avisan.
    let mut session = parse("21/12/26, 9:15 - Iris: Uno\n21/12/26, 9:16 - Bruno: Dos");
    let review = session.review_range(1, 2).unwrap();
    assert!(!review.warnings().contains(&Warning::SimilarLabels));
}
