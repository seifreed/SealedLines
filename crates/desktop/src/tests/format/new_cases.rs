//! Todo expediente que crea el controlador es v2.
use super::*;

/// Fuente con un tramo de tres mensajes y el último entregado. Devuelve el
/// expediente y lo que lleva firmado el archivo escrito.
fn delivered_last_of_three() -> (Desk, CaseView, Opened) {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let (case, file) = deliver_last(&mut desk, 3, "primero");
    let first = opened(&std::fs::read(&file).unwrap());
    (desk, case, first)
}

#[test]
fn v2_is_the_format_of_a_case_the_controller_creates() {
    let (mut desk, case, first) = delivered_last_of_three();
    assert_format(&first, 2);
    assert_eq!(first.receipt["n"], 16);
    assert_eq!(stored_format(&mut desk, &case.receipt_id), 2);
}

/// La fuente ve su tramo con las posiciones del recibo: tres contiguas, la
/// última autorizada.
#[test]
fn v2_case_shows_the_source_its_span_at_the_receipt_positions() {
    let (_desk, case, first) = delivered_last_of_three();
    let own = revealed(&case.lines);
    assert_eq!(own, [own[0], own[0] + 1, own[0] + 2]);
    assert!(own[2] <= 16);
    assert_eq!(case.authorized, [own[2]]);
    assert_eq!(first.delivery["slots"], json!(case.authorized));
}

/// Quien recibe tiene delante las dieciséis posiciones.
#[test]
fn v2_case_shows_the_recipient_the_whole_bucket() {
    let (_desk, case, _) = delivered_last_of_three();
    assert_eq!(case.recipient.len(), 16);
    assert_eq!(revealed(&case.recipient), case.authorized);
}

/// Otro destinatario para el mismo tramo es otro expediente, también v2.
#[test]
fn v2_is_the_format_of_a_case_for_another_recipient() {
    let (mut desk, case, _) = delivered_last_of_three();
    desk.run(Action::ShareAgain {});
    let (other, file) = share(&mut desk, 1, "segundo", false);
    assert_ne!(other.receipt_id, case.receipt_id);
    assert_format(&opened(&std::fs::read(&file).unwrap()), 2);
    assert_eq!(stored_format(&mut desk, &other.receipt_id), 2);
}
