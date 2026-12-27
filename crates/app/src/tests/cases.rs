//! Expedientes del almacén abierto: la lista por páginas, abrir uno con lo
//! que se puede hacer con sus salidas, y borrarlo solo con confirmación.
use super::{
    bench::{Bench, three_lines},
    desk::Desk,
};
use crate::{
    AppError, Confirmation, Mode, OperationId, VaultError,
    cases::{OpenedCase, check_exchange, delete_case, list_page, open_case, source_lines},
    ports::{CASES_PER_PAGE, CaseIndex as _, Clock as _, SourceStore as _},
    request::{cancel_request, compare_receipt},
    test_support::MemoryStore,
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::{Error, FrozenLine, test_support::issue_v1};

/// Guarda los expedientes ficticios de esos números: un mensaje cada uno y
/// su propia etiqueta.
fn fill(bench: &mut Bench, numbers: std::ops::Range<usize>) {
    for number in numbers {
        let line = FrozenLine {
            alias: "A".into(),
            text: "Mensaje ficticio".into(),
        };
        let mut source = issue_v1(vec![line], format!("Destino {number}")).unwrap();
        let now = bench.clock.now();
        let preview = source.preview_initial(&[1], now).unwrap();
        source.approve(preview, true, now).unwrap();
        bench.store.save_source(&source, None).unwrap();
    }
}

#[test]
fn list_of_an_empty_store_has_no_entries_and_no_next_page() {
    let store = MemoryStore::new(Mode::Source);
    let page = list_page(&store, 0).unwrap();
    assert!(page.entries.is_empty());
    assert!(!page.has_next);
}

#[test]
fn list_entry_carries_the_receipt_and_the_label() {
    let desk = Desk::new();
    let source = list_page(&desk.source, 0).unwrap();
    assert_eq!(source.entries.len(), 1);
    assert_eq!(source.entries[0].id, desk.id);
    assert_eq!(source.entries[0].label.as_deref(), Some("Destino ficticio"));
    // El lector no guarda etiqueta: es de la fuente.
    let viewer = list_page(&desk.viewer, 0).unwrap();
    assert_eq!(viewer.entries[0].id, desk.id);
    assert_eq!(viewer.entries[0].label, None);
}

/// Una página llena no anuncia otra si detrás no hay nada; con un expediente
/// más, sí, y esa segunda página es la última.
#[test]
fn list_announces_a_next_page_only_when_there_is_one() {
    assert_eq!(CASES_PER_PAGE, 100);
    let mut bench = Bench::new();
    fill(&mut bench, 0..CASES_PER_PAGE);
    let full = list_page(&bench.store, 0).unwrap();
    assert_eq!(full.entries.len(), CASES_PER_PAGE);
    assert!(!full.has_next);
    fill(&mut bench, CASES_PER_PAGE..CASES_PER_PAGE + 1);
    assert!(list_page(&bench.store, 0).unwrap().has_next);
    let last = list_page(&bench.store, 1).unwrap();
    assert_eq!(last.entries.len(), 1);
    assert!(!last.has_next);
    let beyond = list_page(&bench.store, usize::MAX).unwrap();
    assert!(beyond.entries.is_empty());
    assert!(!beyond.has_next);
}

#[test]
fn list_of_a_store_that_cannot_be_read_is_the_store_failure() {
    let desk = Desk::new();
    desk.source.refuse_reads(true);
    assert_eq!(
        list_page(&desk.source, 0),
        Err(AppError::Vault(VaultError::Open))
    );
}

#[test]
fn opened_source_case_offers_its_initial_delivery_again() {
    let desk = Desk::new();
    let opened = open_case(&desk.source.open().any(), &desk.id).unwrap();
    let OpenedCase::Source { case, outputs } = opened else {
        panic!("El almacén de la fuente abre un expediente de la fuente");
    };
    assert_eq!(case.receipt_id(), desk.id);
    assert!(case.private_lines() == three_lines());
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].reserved.operation_id, OperationId::initial());
    assert!(outputs[0].reserved.written);
    assert!(outputs[0].retryable);
    // La misma lista la ve el caso de uso del tramo completo.
    assert!(source_lines(&desk.source, &desk.id).unwrap() == three_lines());
    desk.source.refuse_reads(true);
    assert_eq!(
        open_case(&desk.source.open().any(), &desk.id).err(),
        Some(AppError::Vault(VaultError::Open))
    );
}

/// La petición reservada del lector solo se ofrece otra vez mientras sigue
/// activa: cancelada, consta pero no se puede exportar.
#[test]
fn opened_viewer_case_offers_only_the_requests_it_would_issue_again() {
    let mut desk = Desk::new();
    let (operation_id, _) = desk.ask(1, "/intercambio/peticion.slines");
    let offered = |desk: &Desk| {
        let opened = open_case(&desk.viewer.open().any(), &desk.id).unwrap();
        let OpenedCase::Viewer { outputs, .. } = opened else {
            panic!("El almacén del lector abre un expediente del lector");
        };
        outputs
    };
    let active = offered(&desk);
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].reserved.operation_id, operation_id);
    assert!(active[0].retryable);
    let (id, position) = (desk.id.clone(), desk.position(1));
    cancel_request(&mut desk.viewer, &id, position).unwrap();
    let cancelled = offered(&desk);
    assert_eq!(cancelled.len(), 1);
    assert!(!cancelled[0].retryable);
}

#[test]
fn case_is_not_deleted_without_the_explicit_confirmation() {
    let mut desk = Desk::new();
    let id = desk.id.clone();
    let (refused, events) = capture(|| delete_case(&mut desk.source, &id, false));
    assert_eq!(
        refused,
        Err(AppError::Unconfirmed(Confirmation::DeleteCase))
    );
    let event = named(&events, "case.delete_refused");
    assert_eq!(event.len(), 1);
    assert_eq!(event[0]["level"], "WARN");
    assert_eq!(event[0]["error_code"], "UI_CONFIRMATION");
    assert!(desk.source.contains_case(&id).unwrap());
}

/// Borrar un expediente se lleva sus salidas reservadas y solo toca ese
/// almacén.
#[test]
fn case_deleted_with_confirmation_takes_its_outputs_and_only_from_that_store() {
    let mut desk = Desk::new();
    let id = desk.id.clone();
    assert_eq!(delete_case(&mut desk.source, &id, true), Ok(()));
    assert!(!desk.source.contains_case(&id).unwrap());
    assert!(desk.source.outputs(&id).unwrap().is_empty());
    assert!(list_page(&desk.source, 0).unwrap().entries.is_empty());
    assert!(desk.viewer.contains_case(&id).unwrap());
    assert_eq!(
        source_lines(&desk.source, &id).err(),
        Some(AppError::Vault(VaultError::Open))
    );
}

#[test]
fn exchange_is_closed_only_while_the_comparison_differs() {
    let mut desk = Desk::new();
    let id = desk.id.clone();
    assert_eq!(check_exchange(&desk.viewer, &id), Ok(()));
    compare_receipt(&mut desk.viewer, &id, "otra referencia").unwrap();
    assert_eq!(
        check_exchange(&desk.viewer, &id),
        Err(Error::CompareMismatch.into())
    );
    compare_receipt(&mut desk.viewer, &id, &id).unwrap();
    assert_eq!(check_exchange(&desk.viewer, &id), Ok(()));
}

/// Almacén que no deja listar: cada página falla a su manera.
struct Unlistable;
impl crate::ports::CaseIndex for Unlistable {
    fn list_cases(&self, page: usize) -> Result<Vec<crate::ports::CaseEntry>, VaultError> {
        Err(if page == 0 {
            VaultError::Open
        } else {
            VaultError::Locked
        })
    }
    fn contains_case(&self, _id: &str) -> Result<bool, VaultError> {
        Err(VaultError::Open)
    }
    fn delete_case(&mut self, _id: &str) -> Result<(), VaultError> {
        Err(VaultError::Open)
    }
    fn reserved(&self, _id: &str, _operation: &OperationId) -> Result<Vec<u8>, VaultError> {
        Err(VaultError::Open)
    }
    fn mark_written(&mut self, _id: &str, _operation: &OperationId) -> Result<(), VaultError> {
        Err(VaultError::Open)
    }
    fn outputs(&self, _id: &str) -> Result<Vec<crate::ReservedOutput>, VaultError> {
        Err(VaultError::Open)
    }
}

/// La página pedida se lee antes de mirar si hay otra detrás: si no se
/// puede leer, el fallo es el suyo y no el de la siguiente.
#[test]
fn case_list_fails_with_the_failure_of_the_page_that_was_asked() {
    assert_eq!(
        list_page(&Unlistable, 0),
        Err(AppError::Vault(VaultError::Open))
    );
    assert_eq!(
        list_page(&Unlistable, 1),
        Err(AppError::Vault(VaultError::Locked))
    );
}
