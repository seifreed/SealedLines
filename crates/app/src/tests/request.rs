//! Peticiones del lector sobre almacén y archivos en memoria: qué se
//! comprueba antes de preguntar, qué queda reservado y qué se guarda.
use super::{bench::Resolved as _, desk::Desk};
use crate::{
    AppError, ExportResult, Output, VaultError,
    ports::{CaseIndex as _, ViewerStore as _},
    request::{cancel_request, check_request, compare_receipt, make_request, reactivate_request},
};
use sealedlines_protocol::{Comparison, Error, RequestState, ViewerCase};
use std::path::Path;

const REQUEST: &str = "/intercambio/peticion.slines";

#[test]
fn request_check_accepts_a_private_position_and_changes_nothing() {
    let desk = Desk::new();
    let before = desk.viewer.load_viewer(&desk.id).unwrap().revision();
    assert_eq!(
        check_request(&desk.viewer, &desk.id, desk.position(1)),
        Ok(())
    );
    assert_eq!(
        desk.viewer.load_viewer(&desk.id).unwrap().revision(),
        before
    );
    assert!(desk.viewer.outputs(&desk.id).unwrap().is_empty());
}

#[test]
fn request_check_refuses_what_making_it_would_refuse() {
    let mut desk = Desk::new();
    let exposed = desk.position(3);
    assert_eq!(
        check_request(&desk.viewer, &desk.id, exposed),
        Err(Error::AlreadyExposed.into())
    );
    assert_eq!(
        check_request(&desk.viewer, &desk.id, 0),
        Err(Error::Profile.into())
    );
    assert_eq!(
        check_request(&desk.viewer, "recibo-que-no-esta", 1),
        Err(AppError::Vault(VaultError::Open))
    );
    let (id, hidden) = (desk.id.clone(), desk.position(1));
    compare_receipt(&mut desk.viewer, &id, "otra referencia").unwrap();
    assert_eq!(
        check_request(&desk.viewer, &id, hidden),
        Err(Error::CompareMismatch.into())
    );
}

#[test]
fn request_written_to_a_file_is_the_reserved_one_and_is_marked() {
    let mut desk = Desk::new();
    let (operation_id, reserved) = desk.ask(1, REQUEST);
    assert_eq!(desk.files.contents(Path::new(REQUEST)), Some(reserved));
    let outputs = desk.viewer.outputs(&desk.id).unwrap();
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].operation_id, operation_id);
    assert!(outputs[0].written);
    let case = desk.viewer.load_viewer(&desk.id).unwrap();
    assert_eq!(
        case.request_states(),
        [(desk.position(1), RequestState::Pending)]
    );
}

#[test]
fn request_shown_as_codes_is_reserved_and_writes_no_file() {
    let mut desk = Desk::new();
    let (id, position) = (desk.id.clone(), desk.position(1));
    let files = desk.files.count();
    let result = make_request(&mut desk.viewer_ports(), &id, position, Output::Codes).resolved();
    let Ok(ExportResult::Reserved { operation_id, .. }) = result else {
        panic!("La petición debe quedar reservada: {result:?}");
    };
    let outputs = desk.viewer.outputs(&id).unwrap();
    assert_eq!(outputs[0].operation_id, operation_id);
    assert!(!outputs[0].written);
    assert_eq!(desk.files.count(), files);
}

/// Pedir otra vez la misma posición es la misma petición: la misma salida
/// con los mismos bytes, ahora en otro archivo.
#[test]
fn request_repeated_is_the_same_reserved_output() {
    let mut desk = Desk::new();
    let (first, reserved) = desk.ask(1, REQUEST);
    let (again, same) = desk.ask(1, "/intercambio/otra-vez.slines");
    assert_eq!(again, first);
    assert_eq!(same, reserved);
    assert_eq!(desk.viewer.outputs(&desk.id).unwrap().len(), 1);
}

/// Repetida como códigos después de escrita, la salida sigue constando como
/// escrita y con sus bytes: reservar otra vez no sustituye la que había.
#[test]
fn request_repeated_as_codes_keeps_the_output_as_it_was_written() {
    let mut desk = Desk::new();
    let (first, reserved) = desk.ask(1, REQUEST);
    let (id, position) = (desk.id.clone(), desk.position(1));
    let result = make_request(&mut desk.viewer_ports(), &id, position, Output::Codes).resolved();
    assert_eq!(
        result,
        Ok(ExportResult::Reserved {
            receipt_id: id.clone(),
            operation_id: first.clone(),
        })
    );
    assert_eq!(desk.viewer.reserved(&id, &first), Ok(reserved));
    let outputs = desk.viewer.outputs(&id).unwrap();
    assert_eq!(outputs.len(), 1);
    assert!(outputs[0].written);
}

#[test]
fn request_refused_reserves_and_saves_nothing() {
    let mut desk = Desk::new();
    let (id, exposed) = (desk.id.clone(), desk.position(3));
    let before = desk.viewer.load_viewer(&id).unwrap().revision();
    let output = Output::File(Path::new(REQUEST));
    let result = make_request(&mut desk.viewer_ports(), &id, exposed, output).resolved();
    assert_eq!(result, Err(Error::AlreadyExposed.into()));
    assert!(desk.viewer.outputs(&id).unwrap().is_empty());
    assert_eq!(desk.files.contents(Path::new(REQUEST)), None);
    assert_eq!(desk.viewer.load_viewer(&id).unwrap().revision(), before);
}

/// Si el archivo no llega a escribirse, la petición ya consta en el almacén
/// y queda pendiente de exportar.
#[test]
fn request_whose_file_cannot_be_written_stays_pending() {
    let mut desk = Desk::new();
    let (id, position) = (desk.id.clone(), desk.position(1));
    desk.files.fail_next_write(
        crate::ports::WriteStep::Write,
        std::io::ErrorKind::StorageFull,
    );
    let output = Output::File(Path::new(REQUEST));
    let result = make_request(&mut desk.viewer_ports(), &id, position, output).resolved();
    let outputs = desk.viewer.outputs(&id).unwrap();
    assert_eq!(outputs.len(), 1);
    assert!(!outputs[0].written);
    assert_eq!(
        result,
        Ok(ExportResult::Pending {
            receipt_id: id.clone(),
            operation_id: outputs[0].operation_id.clone(),
        })
    );
    let requested = desk.viewer.load_viewer(&id).unwrap();
    assert_eq!(
        outputs[0].operation_id.as_str(),
        requested.request_id(position).unwrap()
    );
}

#[test]
fn request_cancelled_and_reactivated_is_saved_each_time() {
    let mut desk = Desk::new();
    desk.ask(1, REQUEST);
    let (id, position) = (desk.id.clone(), desk.position(1));
    let state = |desk: &Desk| desk.viewer.load_viewer(&desk.id).unwrap().request_states();
    let done = |result: Result<ViewerCase, AppError>| result.map(drop);
    assert_eq!(
        done(cancel_request(&mut desk.viewer, &id, position)),
        Ok(())
    );
    assert_eq!(state(&desk), [(position, RequestState::Cancelled)]);
    assert_eq!(
        done(cancel_request(&mut desk.viewer, &id, position)),
        Err(Error::RequestMismatch.into())
    );
    assert_eq!(
        done(reactivate_request(&mut desk.viewer, &id, position)),
        Ok(())
    );
    assert_eq!(state(&desk), [(position, RequestState::Pending)]);
    assert_eq!(
        done(reactivate_request(&mut desk.viewer, &id, position)),
        Err(Error::RequestMismatch.into())
    );
}

/// El cotejo se guarda coincida o no: que no coincida es un resultado.
#[test]
fn comparison_is_saved_whether_it_matches_or_not() {
    let mut desk = Desk::new();
    let id = desk.id.clone();
    let saved = |desk: &Desk| desk.viewer.load_viewer(&desk.id).unwrap().comparison();
    assert_eq!(saved(&desk), Comparison::Pending);
    assert_eq!(
        compare_receipt(&mut desk.viewer, &id, "otra referencia").resolved(),
        Ok(Comparison::Mismatch)
    );
    assert_eq!(saved(&desk), Comparison::Mismatch);
    assert_eq!(
        compare_receipt(&mut desk.viewer, &id, &id).resolved(),
        Ok(Comparison::Matched)
    );
    assert_eq!(saved(&desk), Comparison::Matched);
}

#[test]
fn request_file_that_already_exists_is_not_replaced() {
    let mut desk = Desk::new();
    let (id, position) = (desk.id.clone(), desk.position(1));
    let taken = Output::File(Path::new(super::desk::INITIAL));
    let before = desk.files.contents(Path::new(super::desk::INITIAL));
    let result = make_request(&mut desk.viewer_ports(), &id, position, taken).resolved();
    assert_eq!(desk.files.contents(Path::new(super::desk::INITIAL)), before);
    let outputs = desk.viewer.outputs(&id).unwrap();
    assert_eq!(outputs.len(), 1);
    assert!(!outputs[0].written);
    assert_eq!(
        result,
        Ok(ExportResult::Pending {
            receipt_id: id.clone(),
            operation_id: outputs[0].operation_id.clone(),
        })
    );
    // En otra ruta sale la misma petición y queda anotada.
    desk.ask(1, REQUEST);
    assert!(desk.viewer.outputs(&id).unwrap()[0].written);
}
