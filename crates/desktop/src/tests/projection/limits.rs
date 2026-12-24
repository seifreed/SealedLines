//! Límites y páginas: los que el núcleo aplica.
use super::*;

/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };

fn review(desk: &mut Desk, page: usize) -> (usize, bool) {
    let query = String::new();
    let view = desk.run(Action::ReviewPage(ReviewPage { page, query }));
    let Screen::Import { rows, has_next, .. } = view.screen else {
        panic!("Revisión de la importación")
    };
    (rows.len(), has_next)
}

fn listed(desk: &mut Desk, page: usize) -> (usize, bool) {
    let Screen::Cases {
        cases, has_next, ..
    } = desk.run(Action::List(List { page })).screen
    else {
        panic!("Lista de expedientes")
    };
    (cases.len(), has_next)
}

#[test]
fn projection_import_has_next_is_what_the_next_page_returns() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    // Una página llena justa no tiene otra detrás; con uno más, sí.
    for (total, pages) in [
        (100, [(100, false), (0, false)]),
        (101, [(100, true), (1, false)]),
    ] {
        desk.import(".txt", &transcript(total));
        for (page, expected) in pages.into_iter().enumerate() {
            assert_eq!(review(&mut desk, page), expected, "{total} registros");
        }
    }
}

/// Sobre SQLCipher real: la página la corta el almacén.
#[test]
fn projection_cases_has_next_is_what_the_store_returns_for_the_next_page() {
    let mut desk = Desk::disk();
    desk.unlock(DesktopMode::Source);
    assert_eq!(listed(&mut desk, 0), (0, false));
    let lines = vec![FrozenLine {
        alias: "A".into(),
        text: "Texto ficticio".into(),
    }];
    for (stored, pages) in [
        (100, [(100, false), (0, false)]),
        (101, [(100, true), (1, false)]),
    ] {
        let vault = probe::source_store(&mut desk.controller);
        let already = vault.list_cases(0).unwrap().len();
        // Cada destinatario lleva su rótulo: el almacén no admite repetidos.
        for number in already..stored {
            let label = format!("Destino ficticio {number}");
            let mut case = issue_v1(lines.clone(), label).unwrap();
            let preview = case.preview_initial_now(&[1]).unwrap();
            // El único mensaje del tramo queda a la vista: se confirma.
            case.decide_now(preview, APPROVE_ALL).unwrap();
            let reservation = Reservation {
                operation_id: &OperationId::initial(),
                kind: Operation::Initial,
                bytes: &case.retry_export(None).unwrap(),
            };
            vault.save_source(&case, Some(reservation)).unwrap();
        }
        for (page, expected) in pages.into_iter().enumerate() {
            assert_eq!(listed(&mut desk, page), expected, "{stored} expedientes");
        }
    }
}

/// Intenta crear el almacén de la fuente con esa frase. Devuelve los límites
/// que enseñaba la pantalla y el código del rechazo, si lo hubo.
fn create_with(phrase: String) -> (Limits, Option<&'static str>) {
    let mut desk = Desk::memory();
    let mode = DesktopMode::Source;
    let shown = desk.run(Action::SelectMode(SelectMode { mode })).limits;
    let view = desk.attempt(Action::Unlock(Unlock {
        phrase: phrase.clone().into(),
        confirmation: Some(phrase.into()),
    }));
    (shown, view.error_code)
}

/// El mínimo cuenta caracteres, no bytes.
#[test]
fn projection_phrase_minimum_is_the_one_the_core_enforces() {
    let limits = Limits::CORE;
    let refused = (limits, Some("VAULT_PHRASE"));
    let accepted = (limits, None);
    assert_eq!(
        create_with("ñ".repeat(limits.phrase_min_chars - 1)),
        refused
    );
    assert_eq!(create_with("ñ".repeat(limits.phrase_min_chars)), accepted);
}

#[test]
fn projection_phrase_maximum_is_the_one_the_core_enforces() {
    let limits = Limits::CORE;
    let refused = (limits, Some("VAULT_PHRASE"));
    let accepted = (limits, None);
    assert_eq!(create_with("f".repeat(limits.phrase_max_bytes)), accepted);
    assert_eq!(
        create_with("f".repeat(limits.phrase_max_bytes + 1)),
        refused
    );
}

/// Fuente con un borrador de un mensaje. Devuelve el código con el que el
/// núcleo responde a la vista previa de ese rótulo y esas posiciones.
fn preview(label: String, slots: Vec<u16>) -> Option<&'static str> {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Texto ficticio"]);
    desk.attempt(Action::PreviewInitial(PreviewInitial { label, slots }))
        .error_code
}

#[test]
fn projection_label_of_the_maximum_length_is_accepted() {
    let limits = Limits::CORE;
    assert_eq!(preview("ñ".repeat(limits.label_max_chars), vec![1]), None);
}

/// La interfaz no valida el borrador: sin rótulo, con uno demasiado largo o
/// sin posiciones lo rechaza el núcleo, con el mismo código que deja en el
/// registro.
#[test]
fn projection_draft_the_interface_did_not_validate_is_refused_by_the_core() {
    let limits = Limits::CORE;
    for (label, slots) in [
        ("ñ".repeat(limits.label_max_chars + 1), vec![1]),
        ("   ".into(), vec![1]),
        (String::new(), vec![1]),
        ("Destino ficticio".into(), vec![]),
    ] {
        assert_eq!(preview(label, slots), Some("PROTO_DRAFT"));
    }
}

/// Importa una conversación y devuelve el código del rechazo y su motivo.
fn import_refusal(desk: &mut Desk, bytes: &[u8]) -> (Option<&'static str>, Option<Help>) {
    desk.offer(desk.write("limite.txt", bytes));
    let view = desk.attempt(pick_transcript());
    (view.error_code, view.help)
}

fn refused(reason: ImportReason) -> Option<Help> {
    Some(Help::Import { reason })
}

/// Un registro por línea: el último admitido y uno más.
#[test]
fn projection_import_record_limit_is_the_one_the_importer_enforces() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let limits = desk.run(Action::Status {}).limits;
    let records = transcript(limits.import_max_records);
    assert_eq!(import_refusal(&mut desk, &records), (None, None));
    let one_more = transcript(limits.import_max_records + 1);
    assert_eq!(
        import_refusal(&mut desk, &one_more),
        (Some("IMP_COUNT"), refused(ImportReason::Count))
    );
}

/// Un solo mensaje que llena el archivo justo hasta el límite y un byte más.
#[test]
fn projection_import_size_limit_is_the_one_the_importer_enforces() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let limits = desk.run(Action::Status {}).limits;
    let header = "21/12/26, 9:15 - Iris: ";
    let filled = |size: usize| format!("{header}{}\n", "a".repeat(size - header.len() - 1));
    let largest = filled(limits.import_max_bytes);
    assert_eq!(largest.len(), limits.import_max_bytes);
    assert_eq!(import_refusal(&mut desk, largest.as_bytes()), (None, None));
    let too_large = filled(limits.import_max_bytes + 1);
    assert_eq!(
        import_refusal(&mut desk, too_large.as_bytes()),
        (Some("IMP_SIZE"), refused(ImportReason::Size))
    );
}

#[test]
fn projection_scan_limit_is_the_one_the_reader_enforces() {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    let limit = desk.run(Action::ScanStart {}).limits.scan_max_pixels;
    let side = limit.isqrt();
    assert_eq!(side * side, limit);
    let mut image = |width: usize, height: usize| {
        let luma = BASE64_STANDARD.encode(vec![200u8; width * height]);
        desk.attempt(Action::ScanFrame(ScanFrame {
            width,
            height,
            luma,
        }))
        .error_code
    };
    // Una imagen sin códigos del tamaño máximo se lee; con una fila más, no.
    assert_eq!(image(side, side), None);
    assert_eq!(image(side, side + 1), Some("QR_IMAGE"));
}

/// Fuente con siete registros importados. Devuelve los extremos que
/// propone la pantalla y el total.
fn seven_records() -> (Desk, usize, usize, usize) {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let Screen::Import { bounds, total, .. } = desk.import(".txt", &transcript(7)).screen else {
        panic!("Revisión de la importación")
    };
    let Some(RangeBounds { first, last }) = bounds else {
        panic!("Extremos del tramo")
    };
    (desk, first, last, total)
}
fn prepare(desk: &mut Desk, start: usize, end: usize) -> Option<&'static str> {
    desk.attempt(Action::PrepareRange(PrepareRange { start, end }))
        .error_code
}

#[test]
fn projection_range_bounds_are_the_first_and_last_record() {
    let (_desk, first, last, total) = seven_records();
    assert_eq!((first, last, total), (1, 7, 7));
}

#[test]
fn projection_range_inside_the_bounds_is_accepted() {
    let (mut desk, first, last, _) = seven_records();
    let mut prepare = |start, end| prepare(&mut desk, start, end);
    assert_eq!(prepare(first, first), None);
    assert_eq!(prepare(last, last), None);
    assert_eq!(prepare(first, last), None);
}

#[test]
fn projection_range_outside_the_bounds_is_refused() {
    let (mut desk, first, last, _) = seven_records();
    let mut prepare = |start, end| prepare(&mut desk, start, end);
    assert_eq!(prepare(first - 1, first), Some("IMP_RANGE"));
    assert_eq!(prepare(last, last + 1), Some("IMP_RANGE"));
}
