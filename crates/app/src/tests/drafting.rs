//! Trabajo de la fuente antes de emitir: qué paso exige cuál y qué invalida a qué.
//! Aquí vive el apoyo que comparte con la búsqueda y la paginación de la revisión.
use crate::{AppError, drafting::Drafting, ports::ExchangeFiles as _, test_support::MemoryFiles};
use sealedlines_protocol::transcript::{Confirmations, DateOrder, ImportError};
use std::path::Path;

mod review_page;

const CHAT: &str = "/conversaciones/chat.txt";

/// Conversación ficticia de `count` mensajes; el número de cada uno va en su
/// texto y los pares los escribe otra persona.
fn transcript(count: usize) -> String {
    (1..=count)
        .map(|n| {
            let author = if n % 2 == 0 { "Bruno" } else { "Iris" };
            format!(
                "21/12/26, 9:{:02} - {author}: Mensaje ficticio {n}\n",
                n % 60
            )
        })
        .collect()
}
/// Trabajo recién empezado con una conversación de `count` mensajes.
fn imported(count: usize) -> Drafting {
    let files = MemoryFiles::default();
    files
        .write_new(Path::new(CHAT), transcript(count).as_bytes())
        .unwrap();
    let mut drafting = Drafting::default();
    drafting.import(&files, Path::new(CHAT)).unwrap();
    drafting
}
/// Números de registro (desde 1) de una página.
fn listed(drafting: &Drafting, page: usize, query: &str) -> (Vec<usize>, bool) {
    let page = drafting.page(page, query).unwrap();
    let records = page.rows.iter().map(|(index, _)| index + 1).collect();
    (records, page.has_next)
}

/// Trabajo con seis mensajes y el tramo del 2 al 4 en revisión.
fn in_review() -> Drafting {
    let mut drafting = imported(6);
    drafting.review_range(2, 4).unwrap();
    drafting
}
/// Trabajo con el tramo del 2 al 4 ya aceptado como borrador.
fn accepted() -> Drafting {
    let mut drafting = in_review();
    drafting
        .accept(sealedlines_protocol::test_support::ALL_CONFIRMED)
        .unwrap();
    drafting
}

#[test]
fn drafting_without_an_import_refuses_every_step_on_the_conversation() {
    let mut empty = Drafting::default();
    assert_eq!(empty.page(0, "").err(), Some(AppError::NoImport));
    assert_eq!(empty.mark_barrier(1).err(), Some(AppError::NoImport));
    assert_eq!(
        empty.set_date_order(DateOrder::DayMonth).err(),
        Some(AppError::NoImport)
    );
    assert_eq!(empty.review_range(1, 2).err(), Some(AppError::NoImport));
}

#[test]
fn drafting_accept_without_a_reviewed_range_says_so() {
    let mut empty = Drafting::default();
    assert_eq!(
        empty
            .accept(sealedlines_protocol::test_support::ALL_CONFIRMED)
            .err(),
        Some(AppError::NoReview)
    );
}

#[test]
fn drafting_draft_without_an_accepted_range_says_so() {
    let empty = Drafting::default();
    assert_eq!(empty.draft().err(), Some(AppError::NoDraft));
}

#[test]
fn drafting_page_beyond_what_can_be_counted_is_out_of_range() {
    let drafting = imported(3);
    assert_eq!(
        drafting.page(usize::MAX, "").err(),
        Some(AppError::PageOutOfRange)
    );
}

#[test]
fn drafting_review_range_gives_the_rows_of_the_range() {
    let mut drafting = imported(6);
    assert_eq!(drafting.review_range(2, 4).unwrap().rows().len(), 3);
}

/// Cambiar la conversación invalida el tramo que se revisó con ella.
#[test]
fn drafting_changing_the_conversation_discards_the_reviewed_range() {
    let mut drafting = in_review();
    drafting.mark_barrier(6).unwrap();
    assert_eq!(
        drafting
            .accept(sealedlines_protocol::test_support::ALL_CONFIRMED)
            .err(),
        Some(AppError::NoReview)
    );
}

#[test]
fn drafting_range_reviewed_again_after_a_change_can_be_accepted() {
    let mut drafting = in_review();
    drafting.mark_barrier(6).unwrap();
    drafting.review_range(2, 4).unwrap();
    assert_eq!(
        drafting
            .accept(sealedlines_protocol::test_support::ALL_CONFIRMED)
            .unwrap()
            .len(),
        3
    );
}

/// Aceptado: queda el borrador y la conversación con nombres se suelta.
#[test]
fn drafting_accepted_range_becomes_the_draft_and_releases_the_conversation() {
    let mut drafting = accepted();
    assert_eq!(drafting.draft().unwrap().len(), 3);
    assert_eq!(drafting.page(0, "").err(), Some(AppError::NoImport));
    assert_eq!(
        drafting
            .accept(sealedlines_protocol::test_support::ALL_CONFIRMED)
            .err(),
        Some(AppError::NoReview)
    );
}

/// Emitido, ya no hay borrador pendiente.
#[test]
fn drafting_emitted_leaves_no_draft() {
    let mut drafting = accepted();
    drafting.emitted();
    assert_eq!(drafting.draft().err(), Some(AppError::NoDraft));
}

/// Sin las confirmaciones el dominio no acepta: se puede confirmar de nuevo.
#[test]
fn drafting_accept_without_every_confirmation_is_refused_and_can_be_repeated() {
    let mut drafting = in_review();
    let unconfirmed = Confirmations {
        boundaries: false,
        participants: true,
        warnings: true,
    };
    assert_eq!(
        drafting.accept(unconfirmed).err(),
        Some(AppError::Import(ImportError::Review))
    );
    assert_eq!(
        drafting
            .accept(sealedlines_protocol::test_support::ALL_CONFIRMED)
            .unwrap()
            .len(),
        3
    );
}

/// Un tramo ofrecido a otro destinatario pasa a ser el borrador.
#[test]
fn drafting_range_offered_to_another_recipient_becomes_the_draft() {
    let mut drafting = accepted();
    let lines = drafting.draft().unwrap().to_vec();
    drafting.emitted();
    assert_eq!(drafting.draft().err(), Some(AppError::NoDraft));
    drafting.offer(lines);
    assert_eq!(drafting.draft().unwrap().len(), 3);
}

/// Un archivo que no se puede leer deja el trabajo como estaba.
#[test]
fn drafting_unreadable_file_keeps_the_draft() {
    let mut drafting = accepted();
    let files = MemoryFiles::default();
    assert_eq!(
        drafting.import(&files, Path::new(CHAT)).err(),
        Some(AppError::Import(ImportError::Input))
    );
    assert_eq!(drafting.draft().unwrap().len(), 3);
}

/// Uno legible empieza de nuevo: el borrador anterior se descarta.
#[test]
fn drafting_new_import_discards_the_previous_draft() {
    let mut drafting = accepted();
    let files = MemoryFiles::default();
    files
        .write_new(Path::new(CHAT), transcript(4).as_bytes())
        .unwrap();
    drafting.import(&files, Path::new(CHAT)).unwrap();
    assert_eq!(drafting.draft().err(), Some(AppError::NoDraft));
}

/// Un tramo rechazado descarta igualmente el que hubiera en revisión.
#[test]
fn drafting_rejected_range_discards_the_one_in_review() {
    let mut drafting = imported(4);
    drafting.review_range(1, 2).unwrap();
    assert_eq!(
        drafting.review_range(3, 99).err(),
        Some(AppError::Import(ImportError::Range))
    );
    assert_eq!(
        drafting
            .accept(sealedlines_protocol::test_support::ALL_CONFIRMED)
            .err(),
        Some(AppError::NoReview)
    );
}

/// Revisar otro tramo descarta el borrador que hubiera, se acepte o se
/// rechace el tramo: lo que se va a emitir es lo último que se revisó.
#[test]
fn drafting_reviewing_a_range_discards_the_previous_draft() {
    let offered = accepted().draft().unwrap().to_vec();
    for (end, reviewed) in [(4, true), (99, false)] {
        let mut drafting = imported(6);
        drafting.offer(offered.clone());
        assert_eq!(drafting.draft().unwrap().len(), 3);
        let refusal = (!reviewed).then_some(AppError::Import(ImportError::Range));
        assert_eq!(drafting.review_range(2, end).err(), refusal, "{end}");
        assert_eq!(drafting.draft().err(), Some(AppError::NoDraft), "{end}");
    }
}

/// Hay trabajo a medias con cualquiera de las tres cosas que solo viven en
/// memoria: la conversación importada, el tramo en revisión o el borrador.
#[test]
fn drafting_is_in_progress_with_an_import_a_review_or_a_draft() {
    assert!(!Drafting::default().in_progress());
    assert!(imported(3).in_progress());
    assert!(in_review().in_progress());
    // Aceptado, solo queda el borrador; emitido, nada.
    let mut drafting = accepted();
    assert!(drafting.in_progress());
    drafting.emitted();
    assert!(!drafting.in_progress());
}
