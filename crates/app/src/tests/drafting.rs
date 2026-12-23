//! Trabajo de la fuente antes de emitir: qué invalida a qué, la búsqueda y
//! la paginación de la revisión.
use crate::{
    AppError,
    drafting::{Drafting, REVIEW_PAGE},
    ports::ExchangeFiles as _,
    test_support::MemoryFiles,
};
use sealedlines_protocol::transcript::{Confirmations, DateOrder, ImportError};
use std::path::Path;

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

#[test]
fn drafting_without_its_previous_step_says_which_one_is_missing() {
    let mut empty = Drafting::default();
    assert_eq!(empty.page(0, "").err(), Some(AppError::NoImport));
    assert_eq!(empty.mark_barrier(1).err(), Some(AppError::NoImport));
    assert_eq!(
        empty.set_date_order(DateOrder::DayMonth).err(),
        Some(AppError::NoImport)
    );
    assert_eq!(empty.review_range(1, 2).err(), Some(AppError::NoImport));
    assert_eq!(
        empty.accept(Confirmations::ALL).err(),
        Some(AppError::NoRange)
    );
    assert_eq!(empty.draft().err(), Some(AppError::NoDraft));
    let drafting = imported(3);
    assert_eq!(
        drafting.page(usize::MAX, "").err(),
        Some(AppError::PageOutOfRange)
    );
}

#[test]
fn drafting_review_is_paged_and_says_whether_another_page_follows() {
    let drafting = imported(2 * REVIEW_PAGE + 5);
    let (first, more) = listed(&drafting, 0, "");
    assert_eq!(first, (1..=REVIEW_PAGE).collect::<Vec<_>>());
    assert!(more);
    let (last, more) = listed(&drafting, 2, "");
    assert_eq!(
        last,
        (2 * REVIEW_PAGE + 1..=2 * REVIEW_PAGE + 5).collect::<Vec<_>>()
    );
    assert!(!more);
    // Una página que no existe está vacía, no es un fallo.
    assert_eq!(listed(&drafting, 3, ""), (Vec::new(), false));
    // Justo una página: no anuncia otra.
    assert!(!listed(&imported(REVIEW_PAGE), 0, "").1);
}

#[test]
fn drafting_search_ignores_case_and_looks_at_text_and_label() {
    let drafting = imported(12);
    assert_eq!(listed(&drafting, 0, "FICTICIO 12").0, [12]);
    assert_eq!(listed(&drafting, 0, "bruno").0, [2, 4, 6, 8, 10, 12]);
    assert_eq!(listed(&drafting, 0, "ficticio 1").0, [1, 10, 11, 12]);
    assert!(listed(&drafting, 0, "no aparece").0.is_empty());
    // La búsqueda se pagina sobre lo que casa, no sobre el archivo.
    let long = imported(2 * REVIEW_PAGE + 2);
    let (page, more) = listed(&long, 1, "Bruno");
    assert_eq!((page.len(), more), (1, false));
}

#[test]
fn drafting_going_back_a_step_discards_the_following_ones() {
    let mut drafting = imported(6);
    assert_eq!(drafting.review_range(2, 4).unwrap().rows().len(), 3);
    // Cambiar la conversación invalida el tramo que se revisó con ella.
    drafting.mark_barrier(6).unwrap();
    assert_eq!(
        drafting.accept(Confirmations::ALL).err(),
        Some(AppError::NoRange)
    );
    drafting.review_range(2, 4).unwrap();
    assert_eq!(drafting.accept(Confirmations::ALL).unwrap().len(), 3);
    // Aceptado: queda el borrador y la conversación con nombres se suelta.
    assert_eq!(drafting.draft().unwrap().len(), 3);
    assert_eq!(drafting.page(0, "").err(), Some(AppError::NoImport));
    assert_eq!(
        drafting.accept(Confirmations::ALL).err(),
        Some(AppError::NoRange)
    );
    // Emitido, ya no hay borrador pendiente.
    drafting.emitted();
    assert_eq!(drafting.draft().err(), Some(AppError::NoDraft));
}

#[test]
fn drafting_a_rejected_step_keeps_what_can_still_be_used() {
    let mut drafting = imported(6);
    drafting.review_range(2, 4).unwrap();
    // Sin las confirmaciones el dominio no acepta: se puede confirmar de nuevo.
    let unconfirmed = Confirmations {
        boundaries: false,
        participants: true,
        warnings: true,
    };
    assert_eq!(
        drafting.accept(unconfirmed).err(),
        Some(AppError::Import(ImportError::Review))
    );
    assert_eq!(drafting.accept(Confirmations::ALL).unwrap().len(), 3);
    // Un tramo ofrecido a otro destinatario pasa a ser el borrador.
    let lines = drafting.draft().unwrap().to_vec();
    drafting.emitted();
    assert_eq!(drafting.offer(lines).len(), 3);
    // Un archivo que no se puede leer deja el trabajo como estaba.
    let files = MemoryFiles::default();
    assert!(drafting.import(&files, Path::new(CHAT)).is_err());
    assert_eq!(drafting.draft().unwrap().len(), 3);
    // Uno legible empieza de nuevo: el borrador anterior se descarta.
    files
        .write_new(Path::new(CHAT), transcript(4).as_bytes())
        .unwrap();
    drafting.import(&files, Path::new(CHAT)).unwrap();
    assert_eq!(drafting.draft().err(), Some(AppError::NoDraft));
    // Un tramo rechazado descarta igualmente el que hubiera en revisión.
    drafting.review_range(1, 2).unwrap();
    assert!(drafting.review_range(3, 99).is_err());
    assert_eq!(
        drafting.accept(Confirmations::ALL).err(),
        Some(AppError::NoRange)
    );
}
