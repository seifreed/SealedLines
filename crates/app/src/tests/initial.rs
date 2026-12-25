//! Entrega inicial: formato del expediente nuevo, traducción de lo elegido y etiqueta.
use super::bench::{Bench, three_lines};
use crate::{
    AppError, ExportResult, Output,
    initial::{check_initial, preview_chosen, preview_initial},
    ports::CaseIndex as _,
};
use sealedlines_diagnostics::testing::capture;
use sealedlines_protocol::{
    Error,
    test_support::{FormatVersion as _, ReceiptLayout as _, issue_v2_at},
};
use std::path::Path;

/// Decisión 0025: el caso de uso emite todo expediente nuevo en v2.
#[test]
fn initial_new_case_is_v2_and_padded_to_sixteen_positions() {
    let mut bench = Bench::new();
    let (source, preview) = bench.reviewed();
    assert_eq!(source.format_version(), 2);
    assert_eq!(source.receipt_positions(), 16);
    assert_eq!(preview.output().len(), 16);
}

/// Decisión 0025: el número de cada mensaje del borrador se traduce a su posición en el
/// recibo. Se eligió el tercer mensaje: su posición es la tercera del tramo, esté donde
/// esté el tramo dentro del recibo.
#[test]
fn initial_choice_is_translated_to_receipt_positions() {
    let mut bench = Bench::new();
    let (source, preview) = bench.reviewed();
    let third = source.first_position() + 2;
    assert_eq!(preview.cumulative(), [third]);
    assert_eq!(source.position_of(3), third);
}

/// Tres mensajes en un recibo de dieciséis posiciones: el tramo al principio, en medio
/// y al final.
const OFFSETS: [u16; 3] = [0, 6, 13];

/// Un número que no es de ningún mensaje del borrador se rechaza: nunca
/// selecciona una posición de relleno, empiece donde empiece el tramo.
#[test]
fn initial_choice_outside_the_draft_is_rejected_wherever_the_range_starts() {
    let bench = Bench::new();
    let draft = three_lines;
    for offset in OFFSETS {
        let source = issue_v2_at(draft(), "Destino".into(), offset).unwrap();
        assert_eq!(source.first_position(), offset + 1);
        for chosen in [&[0][..], &[4], &[16], &[3, 4], &[u16::MAX], &[]] {
            let refused = preview_chosen(&source, &bench.clock, chosen);
            assert!(matches!(refused, Err(Error::Draft)), "{offset}: {chosen:?}");
        }
    }
}

#[test]
fn initial_choice_inside_the_draft_is_translated_wherever_the_range_starts() {
    let bench = Bench::new();
    let draft = three_lines;
    for offset in OFFSETS {
        let source = issue_v2_at(draft(), "Destino".into(), offset).unwrap();
        let accepted = preview_chosen(&source, &bench.clock, &[1, 3]).unwrap();
        assert_eq!(accepted.cumulative(), [offset + 1, offset + 3]);
    }
}

/// Lo que el caso de uso completo rechaza es lo mismo.
#[test]
fn initial_use_case_rejects_a_choice_outside_the_draft() {
    let mut bench = Bench::new();
    let refused = preview_initial(&mut bench.ports(), three_lines(), "Destino".into(), &[4]);
    assert!(matches!(refused, Err(AppError::Protocol(Error::Draft))));
}

/// Banco con una primera entrega ya escrita. Devuelve también su identificador.
fn with_a_first_delivery() -> (Bench, String) {
    let mut bench = Bench::new();
    let first = Path::new("/intercambio/primera.slines");
    let ExportResult::Written { receipt_id, .. } = bench.commit(first) else {
        panic!("La primera entrega debe escribirse");
    };
    (bench, receipt_id)
}
/// En el almacén sigue habiendo solo el primer expediente.
fn assert_only_the_first_case(bench: &Bench, receipt_id: &str) {
    let listed = bench.store.list_cases(0).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, receipt_id);
    assert_eq!(listed[0].label.as_deref(), Some("Destino ficticio"));
}

/// Decisión 0006: cada destinatario lleva una etiqueta distinta. Lo decide
/// el caso de uso al pedir la vista, antes de firmar el recibo: la persona
/// lo sabe sobre el borrador, sin haber revisado nada ni elegido dónde
/// guardar.
#[test]
fn initial_label_of_another_case_is_refused_when_asking_for_the_view() {
    let (mut bench, receipt_id) = with_a_first_delivery();
    let (refused, events) = capture(|| bench.try_reviewed().map(|_| ()));
    assert_eq!(refused, Err(AppError::LabelTaken));
    // Consta una vez, sin la etiqueta.
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "issuance.label_taken");
    assert_eq!(events[0]["level"], "WARN");
    assert_only_the_first_case(&bench, &receipt_id);
}

/// Antes de preguntar dónde guardar ya se sabe si falta confirmar que todo
/// el tramo quedará visible: sin esa confirmación no se sigue.
#[test]
fn initial_view_of_the_whole_range_is_refused_until_it_is_confirmed() {
    let mut bench = Bench::new();
    let label = "Destino ficticio".into();
    let (source, preview) =
        preview_initial(&mut bench.ports(), three_lines(), label, &[1, 2, 3]).unwrap();
    assert_eq!(
        check_initial(&bench.store, &source, &preview, false),
        Err(Error::ConsentRequired.into())
    );
    assert_eq!(check_initial(&bench.store, &source, &preview, true), Ok(()));
}

/// Dos vistas pedidas con la misma etiqueta mientras ninguna se ha emitido:
/// emitida la primera, la segunda se rechaza al emitir, antes de anotar o
/// guardar nada. Ni archivo ni expediente nuevo.
#[test]
fn initial_label_taken_since_the_view_is_refused_before_saving_anything() {
    let mut bench = Bench::new();
    let (source, preview) = bench.reviewed();
    let first = Path::new("/intercambio/primera.slines");
    let ExportResult::Written { receipt_id, .. } = bench.commit(first) else {
        panic!("La primera entrega debe escribirse");
    };
    let second = Path::new("/intercambio/segunda.slines");
    let refused = bench.issue(source, preview, Output::File(second), false);
    assert_eq!(refused, Err(AppError::LabelTaken));
    assert_eq!(bench.files.contents(second), None);
    assert_only_the_first_case(&bench, &receipt_id);
}
