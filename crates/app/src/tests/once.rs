//! Cada caso de uso que guarda un expediente lo restaura una sola vez y
//! devuelve la copia que guardó: quien la enseña no tiene que cargarla otra
//! vez. Restaurar repite toda la verificación de lo guardado, así que cada
//! restauración de más se paga entera. Se cuenta por el evento que deja,
//! `case.restored`, no por el reloj.
use super::{
    bench::Bench,
    desk::{Desk, INITIAL},
};
use crate::{
    Mode, OperationId, Output,
    cases::{AnyCase, OfferedOutput, OpenedCase, open_case, opened},
    drafting::Drafting,
    grant::{deny_request, grant_request},
    import::accept_delivery,
    initial::commit_initial,
    ports::{AnyStore, Exchange, SourceStore as _, ViewerStore as _},
    request::{cancel_request, compare_receipt, make_request, reactivate_request},
    retry::retry_export,
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::{Comparison, ImportResult, SourceCase, ViewerCase};
use std::path::Path;

const REQUEST: &str = "/intercambio/peticion.slines";
const GRANT: &str = "/intercambio/ampliacion.slines";

/// Lo que hizo `run` y cuántas veces restauró un expediente.
fn counted<T>(run: impl FnOnce() -> T) -> (T, usize) {
    let (out, events) = capture(run);
    assert!(named(&events, "case.restore_failed").is_empty());
    (out, named(&events, "case.restored").len())
}
/// El expediente devuelto es, byte a byte, el que quedó en el almacén.
fn assert_viewer_is_stored(desk: &Desk, case: &ViewerCase) {
    let stored = desk.viewer.load_viewer(&desk.id).unwrap();
    assert_eq!(*case.snapshot().unwrap(), *stored.snapshot().unwrap());
}
/// Lo mismo para el de la fuente.
fn assert_source_is_stored(desk: &Desk, case: &SourceCase) {
    let stored = desk.source.load_source(&desk.id).unwrap();
    assert_eq!(*case.snapshot().unwrap(), *stored.snapshot().unwrap());
}
/// Las salidas de un expediente abierto, y su instantánea.
fn shown(opened: OpenedCase) -> (Vec<OfferedOutput>, Vec<u8>) {
    match opened {
        OpenedCase::Source { case, outputs } => (outputs, case.snapshot().unwrap().to_vec()),
        OpenedCase::Viewer { case, outputs } => (outputs, case.snapshot().unwrap().to_vec()),
    }
}

#[test]
fn request_use_cases_restore_once_and_return_the_stored_case() {
    let mut desk = Desk::new();
    let (id, position) = (desk.id.clone(), desk.position(1));
    let output = Output::File(Path::new(REQUEST));
    let (made, restores) =
        counted(|| make_request(&mut desk.viewer_ports(), &id, position, output));
    assert_eq!(restores, 1);
    assert_viewer_is_stored(&desk, &made.unwrap().case);

    let (case, restores) = counted(|| cancel_request(&mut desk.viewer, &id, position));
    assert_eq!(restores, 1);
    assert_viewer_is_stored(&desk, &case.unwrap());

    let (case, restores) = counted(|| reactivate_request(&mut desk.viewer, &id, position));
    assert_eq!(restores, 1);
    assert_viewer_is_stored(&desk, &case.unwrap());

    let (compared, restores) = counted(|| compare_receipt(&mut desk.viewer, &id, &id));
    assert_eq!(restores, 1);
    let compared = compared.unwrap();
    assert_eq!(compared.result, Comparison::Matched);
    assert_eq!(compared.case.comparison(), Comparison::Matched);
    assert_viewer_is_stored(&desk, &compared.case);
}

#[test]
fn decisions_restore_once_and_return_the_stored_case() {
    let mut desk = Desk::new();
    let id = desk.id.clone();
    let (_, request) = desk.ask(1, REQUEST);
    let reviewed = desk.review(&request);
    let (denied, restores) =
        counted(|| deny_request(&mut desk.source_ports(), &id, reviewed.preview));
    assert_eq!(restores, 1);
    assert_source_is_stored(&desk, &denied.unwrap().case);

    let reviewed = desk.review(&request);
    let output = Output::File(Path::new(GRANT));
    let (granted, restores) = counted(|| {
        grant_request(
            &mut desk.source_ports(),
            &id,
            reviewed.preview,
            false,
            output,
        )
    });
    assert_eq!(restores, 1);
    let granted = granted.unwrap().case;
    assert_eq!(granted.authorized(), [desk.position(1), desk.position(3)]);
    assert_source_is_stored(&desk, &granted);
}

/// Aceptar una ampliación, y la misma otra vez; la entrega inicial que ya
/// estaba, también una sola restauración.
#[test]
fn accepted_deliveries_restore_once_and_return_the_stored_case() {
    let mut desk = Desk::new();
    let (_, request) = desk.ask(1, REQUEST);
    let grant = desk.grant(&request, GRANT, false);
    let initial = desk.files.contents(Path::new(INITIAL)).unwrap();
    for (bytes, result) in [
        (&grant, ImportResult::Applied),
        (&grant, ImportResult::AlreadyApplied),
        (&initial, ImportResult::AlreadyApplied),
    ] {
        let delivery = desk.open(bytes);
        let (accepted, restores) = counted(|| accept_delivery(&mut desk.viewer, &delivery));
        assert_eq!(restores, 1);
        let accepted = accepted.unwrap();
        assert_eq!(accepted.result, result);
        assert_viewer_is_stored(&desk, &accepted.case);
    }
}

/// El expediente que nace de una entrega inicial, en la fuente y en el
/// lector, no se restaura: se guarda el que se acaba de verificar.
#[test]
fn new_cases_are_stored_without_restoring_anything() {
    let mut bench = Bench::new();
    let (source, preview) = bench.reviewed();
    let output = Output::File(Path::new(INITIAL));
    let (committed, restores) = counted(|| {
        let ports = &mut bench.ports();
        commit_initial(
            ports,
            &mut Drafting::default(),
            source,
            preview,
            output,
            false,
        )
    });
    assert_eq!(restores, 0);
    let source = committed.unwrap().case;
    let stored = bench.store.load_source(source.receipt_id()).unwrap();
    assert_eq!(*source.snapshot().unwrap(), *stored.snapshot().unwrap());

    let initial = bench.files.contents(Path::new(INITIAL)).unwrap();
    let mut desk = Desk::new();
    desk.viewer = crate::test_support::MemoryStore::new(Mode::Viewer);
    let delivery = desk.open(&initial);
    let (accepted, restores) = counted(|| accept_delivery(&mut desk.viewer, &delivery));
    assert_eq!(restores, 0);
    let case = accepted.unwrap().case;
    let stored = desk.viewer.load_viewer(case.receipt_id()).unwrap();
    assert_eq!(*case.snapshot().unwrap(), *stored.snapshot().unwrap());
}

/// Exportar otra vez no cambia el expediente: se devuelve el que se usó
/// para comprobar la salida, del modo que sea.
#[test]
fn retried_exports_restore_once_and_return_the_case_they_checked() {
    let mut desk = Desk::new();
    let id = desk.id.clone();
    let (request, _) = desk.ask(1, REQUEST);
    for (mode, operation_id) in [
        (Mode::Viewer, request),
        (Mode::Source, OperationId::initial()),
    ] {
        let (retried, restores) = counted(|| {
            let mut store = match mode {
                Mode::Source => AnyStore::Source(&mut desk.source),
                Mode::Viewer => AnyStore::Viewer(&mut desk.viewer),
            };
            let mut ports = Exchange {
                store: &mut store,
                files: &desk.files,
                clock: &desk.clock,
                entropy: &mut desk.entropy,
            };
            retry_export(&mut ports, &id, &operation_id, Output::Codes)
        });
        assert_eq!(restores, 1);
        match (mode, retried.unwrap().case) {
            (Mode::Viewer, AnyCase::Viewer(case)) => assert_viewer_is_stored(&desk, &case),
            (Mode::Source, AnyCase::Source(case)) => assert_source_is_stored(&desk, &case),
            _ => panic!("El expediente devuelto es del modo del almacén"),
        }
    }
}

/// Enseñar un expediente ya restaurado da lo mismo que abrirlo, sin
/// restaurarlo: del almacén solo salen sus salidas reservadas.
#[test]
fn showing_a_restored_case_reads_its_outputs_and_restores_nothing() {
    let mut desk = Desk::new();
    let id = desk.id.clone();
    let (_, request) = desk.ask(1, REQUEST);
    desk.ask(2, "/intercambio/otra.slines");
    let cancelled = desk.position(2);
    cancel_request(&mut desk.viewer, &id, cancelled).unwrap();
    desk.grant(&request, GRANT, false);

    let viewer = desk.viewer.load_viewer(&id).unwrap();
    let (shown_viewer, restores) = counted(|| opened(&desk.viewer, viewer.into()));
    assert_eq!(restores, 0);
    let (loaded, restores) = counted(|| open_case(&desk.viewer.open().any(), &id));
    assert_eq!(restores, 1);
    let (outputs, state) = shown(shown_viewer.unwrap());
    assert_eq!((outputs.clone(), state), shown(loaded.unwrap()));
    // Dos peticiones: la cancelada no se ofrece otra vez; la activa, sí.
    let offered: Vec<bool> = outputs.iter().map(|output| output.retryable).collect();
    assert_eq!(offered.len(), 2);
    assert!(offered.contains(&true) && offered.contains(&false));

    let source = desk.source.load_source(&id).unwrap();
    let (shown_source, restores) = counted(|| opened(&desk.source, source.into()));
    assert_eq!(restores, 0);
    let loaded = open_case(&desk.source.open().any(), &id).unwrap();
    let (outputs, state) = shown(shown_source.unwrap());
    assert_eq!((outputs.clone(), state), shown(loaded));
    assert_eq!(outputs.len(), 2);
    assert!(outputs.iter().all(|output| output.retryable));

    // Sin poder leer las salidas no hay nada que enseñar.
    desk.viewer.refuse_reads(true);
    let viewer = ViewerCase::restore(&shown_state(&desk)).unwrap();
    assert_eq!(
        opened(&desk.viewer, viewer.into()).err(),
        Some(crate::AppError::Vault(crate::VaultError::Open))
    );
}

/// Instantánea del expediente del lector, leída con el almacén sano.
fn shown_state(desk: &Desk) -> Vec<u8> {
    desk.viewer.refuse_reads(false);
    let state = desk
        .viewer
        .load_viewer(&desk.id)
        .unwrap()
        .snapshot()
        .unwrap();
    desk.viewer.refuse_reads(true);
    state.to_vec()
}
