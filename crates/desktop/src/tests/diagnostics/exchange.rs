//! Intercambios que no pasan sus comprobaciones, salidas guardadas que
//! dejaron de pasarlas y cotejo del recibo.
use super::*;
use sealedlines_store::test_support::raw_connection;

/// La misma entrega con un carácter de la firma exterior cambiado.
fn tamper_signature(file: &std::path::Path) -> Vec<u8> {
    let mut envelope: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let delivery = envelope["delivery"].as_str().unwrap().to_owned();
    let cut = delivery.len() - 12;
    let flipped = if delivery.as_bytes()[cut] == b'A' {
        "B"
    } else {
        "A"
    };
    let (before, after) = delivery.split_at(cut);
    let after: String = after.chars().skip(1).collect();
    envelope["delivery"] = format!("{before}{flipped}{after}").into();
    serde_json::to_vec(&envelope).unwrap()
}

#[test]
fn diag_rejected_exchange_is_not_reported_as_opened() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Viewer, &requested);
    // Una entrega con la firma alterada supera el tipo, no la verificación.
    let tampered = desk.file("tampered.slines");
    std::fs::write(&tampered, tamper_signature(&desk.file("initial.slines"))).unwrap();
    desk.offer(tampered);
    let (view, events) = capture(|| desk.attempt(Action::ChooseExchange {}));
    assert!(view.error.is_some());
    assert!(named(&events, "exchange.opened").is_empty());
    assert!(named(&events, "exchange.kind_rejected").is_empty());
    assert_eq!(level(&events, "signature.rejected"), ["WARN"]);
    assert!(info_names(&events).is_empty());
}

/// Sobre SQLCipher real: la salida guardada se altera en la base de datos.
#[test]
fn diag_stored_outbox_failing_its_checks_is_one_error() {
    let (mut desk, issued) = Desk::disk_with_initial();
    let case = desk.open(DesktopMode::Source, &issued);
    let operation = case.operations[0].0.clone();
    let tampered = tamper_signature(&desk.file("initial.slines"));
    for (bytes, step, code) in [
        (b"{}".to_vec(), "document", "PROTO_FORMAT"),
        (tampered, "verify", "PROTO_SIGNATURE"),
    ] {
        raw_connection(&desk.vaults().join("source.db"), PHRASE)
            .unwrap()
            .execute("UPDATE outbox SET bytes=?1", [bytes])
            .unwrap();
        let (view, events) = capture(|| {
            desk.attempt(Action::Retry(Retry {
                operation: operation.clone(),
            }))
        });
        assert!(view.error.is_some(), "{step}");
        assert_eq!(named(&events, "operation.completed")[0]["error_code"], code);
        let high = high(&events);
        assert_eq!(high.len(), 1, "{step}: {high:?}");
        assert_eq!(high[0]["level"], "ERROR");
        assert_eq!(high[0]["event_name"], "delivery.retry_mismatch");
        assert_eq!(high[0]["mode"], "source");
        assert_eq!(high[0]["step"], step);
        assert_eq!(high[0]["error_code"], code);
        assert_eq!(high[0]["operation"], "retry");
        for rejected in named(&events, "signature.rejected") {
            assert_eq!(rejected["level"], "DEBUG");
        }
    }
}

/// Un tipo de archivo que no corresponde al modo es un aviso.
#[test]
fn diag_exchange_of_the_other_mode_is_a_warning() {
    let (mut desk, _) = Desk::with_initial();
    desk.unlock(DesktopMode::Source);
    desk.offer(desk.file("initial.slines"));
    let (view, events) = capture(|| desk.attempt(Action::ChooseExchange {}));
    assert_eq!(view.error, Some(Refusal::OnlyRequests));
    let kind = named(&events, "exchange.kind_rejected");
    assert_eq!(kind.len(), 1);
    assert_eq!(kind[0]["level"], "WARN");
    assert_eq!(kind[0]["kind"], "initial");
    assert_eq!(kind[0]["mode"], "source");
    assert!(named(&events, "exchange.opened").is_empty());
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "UI_EXCHANGE_KIND"
    );
}

/// Cotejo del recibo: la discrepancia es un aviso con su código.
#[test]
fn diag_receipt_mismatch_is_a_warning_with_its_code() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Viewer, &requested);
    let (view, events) = capture(|| desk.attempt(Action::Compare(Compare { id: "otro".into() })));
    assert_eq!(view.error, Some(Refusal::CompareMismatch));
    let compared = named(&events, "receipt.compared");
    assert_eq!(compared.len(), 1);
    assert_eq!(compared[0]["result"], "mismatch");
    assert_eq!(compared[0]["level"], "WARN");
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "PROTO_COMPARE_MISMATCH"
    );
}
#[test]
fn diag_receipt_match_is_an_info() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Viewer, &requested);
    let id = requested.receipt_id.as_str();
    let (view, events) = capture(|| desk.attempt(Action::Compare(Compare { id: id.to_owned() })));
    assert!(view.error.is_none());
    let compared = named(&events, "receipt.compared");
    assert_eq!(compared[0]["result"], "matched");
    assert_eq!(compared[0]["level"], "INFO");
}
