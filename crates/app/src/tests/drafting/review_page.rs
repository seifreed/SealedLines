//! La revisión de la conversación importada: paginación y búsqueda.
use super::{imported, listed};
use crate::drafting::REVIEW_PAGE;

/// La revisión enseña cien registros por página.
#[test]
fn review_page_holds_a_hundred_records() {
    assert_eq!(REVIEW_PAGE, 100);
}

#[test]
fn review_first_page_is_full_and_announces_another() {
    let drafting = imported(2 * REVIEW_PAGE + 5);
    let (first, more) = listed(&drafting, 0, "");
    assert_eq!(first, (1..=REVIEW_PAGE).collect::<Vec<_>>());
    assert!(more);
}

#[test]
fn review_last_page_holds_the_rest_and_announces_none() {
    let drafting = imported(2 * REVIEW_PAGE + 5);
    let (last, more) = listed(&drafting, 2, "");
    assert_eq!(
        last,
        (2 * REVIEW_PAGE + 1..=2 * REVIEW_PAGE + 5).collect::<Vec<_>>()
    );
    assert!(!more);
}

/// Una página que no existe está vacía, no es un fallo.
#[test]
fn review_page_past_the_end_is_empty() {
    let drafting = imported(2 * REVIEW_PAGE + 5);
    assert_eq!(listed(&drafting, 3, ""), (Vec::new(), false));
}

/// Justo una página: no anuncia otra.
#[test]
fn review_exactly_one_page_announces_no_other() {
    assert!(!listed(&imported(REVIEW_PAGE), 0, "").1);
}

#[test]
fn search_ignores_case_and_looks_at_the_text() {
    let drafting = imported(12);
    assert_eq!(listed(&drafting, 0, "FICTICIO 12").0, [12]);
    assert_eq!(listed(&drafting, 0, "ficticio 1").0, [1, 10, 11, 12]);
}

/// La mayúscula está en el texto y no en la búsqueda: lo que se pasa a
/// minúsculas es también el texto del registro, no solo lo que se escribe.
#[test]
fn search_in_lowercase_finds_text_written_with_capitals() {
    let drafting = imported(3);
    assert_eq!(listed(&drafting, 0, "mensaje").0, [1, 2, 3]);
}

/// Lo mismo con la etiqueta: «Bruno» se encuentra escribiendo `bruno`, y
/// también `BRUNO`.
#[test]
fn search_looks_at_the_label() {
    let drafting = imported(12);
    assert_eq!(listed(&drafting, 0, "bruno").0, [2, 4, 6, 8, 10, 12]);
    assert_eq!(listed(&drafting, 0, "BRUNO").0, [2, 4, 6, 8, 10, 12]);
    // Un trozo de la etiqueta, sea del principio, del medio o del final.
    for part in ["bru", "run", "uno"] {
        assert_eq!(listed(&drafting, 0, part).0, [2, 4, 6, 8, 10, 12], "{part}");
    }
}

#[test]
fn search_without_a_match_lists_nothing() {
    let drafting = imported(12);
    assert!(listed(&drafting, 0, "no aparece").0.is_empty());
}

/// La búsqueda se pagina sobre lo que casa, no sobre el archivo.
#[test]
fn search_is_paged_over_what_matches() {
    let long = imported(2 * REVIEW_PAGE + 2);
    let (page, more) = listed(&long, 1, "Bruno");
    assert_eq!((page.len(), more), (1, false));
}

/// Sin conversación importada no hay página que enseñar, se pida la que se
/// pida: también una que ni siquiera se puede calcular.
#[test]
fn review_page_without_an_import_says_that_there_is_none() {
    let drafting = crate::drafting::Drafting::default();
    for page in [0, usize::MAX] {
        assert_eq!(
            drafting.page(page, "").err(),
            Some(crate::AppError::NoImport),
            "{page}"
        );
    }
}
