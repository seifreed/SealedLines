use super::*;
use sealedlines_store::test_support::raw_connection;
use stage::Staged;

/// Avisos y errores propios de la acción, sin el cierre de la operación.
fn high(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|event| event["level"] == "WARN" || event["level"] == "ERROR")
        .filter(|event| event["event_name"] != "operation.completed")
        .collect()
}
fn info_names(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .filter(|event| event["level"] == "INFO" && event["event_name"] != "operation.completed")
        .map(|event| event["event_name"].as_str().unwrap())
        .collect()
}

/// Lector: guardar la petición se cancela. No se ha creado nada.
fn viewer_cancelled_request_creates_nothing(desk: &mut Desk, position: u16) {
    let (view, events) = capture(|| {
        desk.attempt(Action::Request(Request {
            position,
            codes: false,
        }))
    });
    assert!(view.error.is_none());
    assert!(named(&events, "request.created").is_empty());
    assert_eq!(info_names(&events), ["delivery.export_result"]);
    assert_eq!(
        named(&events, "delivery.export_result")[0]["result"],
        "cancelled"
    );
}
/// Fuente: aprobar y cancelar el guardado no es una decisión; después sí se aprueba y se escribe la ampliación, cuya ruta devuelve.
fn source_cancels_then_approves(desk: &mut Desk, request: PathBuf) -> PathBuf {
    desk.unlock(DesktopMode::Source);
    desk.offer(request.clone());
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    let (view, events) = capture(|| {
        desk.attempt(Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
        }))
    });
    assert!(view.error.is_none());
    assert!(named(&events, "consent.decided").is_empty());
    assert_eq!(info_names(&events), ["delivery.export_result"]);
    assert_eq!(
        named(&events, "delivery.export_result")[0]["result"],
        "cancelled"
    );
    // Ahora sí se aprueba y se escribe la ampliación.
    desk.offer(request);
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    let grant = desk.file("grant.slines");
    desk.save_to(grant.clone());
    let (view, events) = capture(|| {
        desk.attempt(Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
        }))
    });
    assert!(view.error.is_none());
    assert_eq!(named(&events, "consent.decided").len(), 1);
    grant
}
/// Lector: abrir la ampliación y descartar la vista previa no incorpora nada.
fn viewer_discards_grant_preview(desk: &mut Desk, granted: &Staged) {
    let (id, grant) = (granted.receipt_id.as_str(), granted.file.as_path());
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::OpenCase(OpenCase { id: id.to_owned() }));
    desk.offer(grant.to_owned());
    let (view, events) = capture(|| desk.attempt(Action::ChooseExchange {}));
    assert!(view.error.is_none());
    assert!(named(&events, "delivery.incorporated").is_empty());
    assert!(named(&events, "delivery.accepted").is_empty());
    assert_eq!(level(&events, "delivery.previewed"), ["DEBUG"]);
    assert_eq!(info_names(&events), ["exchange.opened"]);
    assert_eq!(named(&events, "exchange.opened")[0]["kind"], "grant");
    assert!(high(&events).is_empty());
    for event in events.iter().filter(|event| event["level"] == "INFO") {
        let message = event["message"].as_str().unwrap().to_lowercase();
        assert!(!message.contains("incorporad"), "{event}");
    }
    let (_, events) = capture(|| desk.attempt(Action::Discard {}));
    assert!(named(&events, "delivery.incorporated").is_empty());
    assert!(info_names(&events).is_empty());
    let stored = probe::store(&mut desk.controller).load_viewer(id).unwrap();
    let asked = sealedlines_protocol::VisibleLine::Private {
        position: granted.requested,
    };
    assert!(stored.visible_lines().contains(&asked));
}
/// Aceptarla de verdad deja un único INFO de entrega aceptada, y el borrado un único INFO del almacén.
fn viewer_accepts_grant_and_deletes(desk: &mut Desk, grant: PathBuf) {
    desk.offer(grant);
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    let (view, events) = capture(|| {
        desk.attempt(Action::AcceptDelivery(AcceptDelivery {
            preview_id: ticket,
        }))
    });
    assert!(view.error.is_none());
    assert_eq!(info_names(&events), ["delivery.accepted"]);
    assert_eq!(named(&events, "delivery.accepted")[0]["result"], "applied");
    assert_eq!(level(&events, "delivery.incorporated"), ["DEBUG"]);
    assert_eq!(level(&events, "delivery.accept_grant"), ["DEBUG"]);
    assert!(high(&events).is_empty());

    // Borrado: un único INFO, el del almacén, con las filas borradas.
    let (view, events) = capture(|| desk.attempt(Action::Delete(Delete { confirmed: true })));
    assert!(view.error.is_none());
    assert_eq!(info_names(&events), ["case.delete"]);
    assert_eq!(named(&events, "case.delete")[0]["rows"], 1);
    assert_eq!(level(&events, "case.deleted"), ["DEBUG"]);
}

#[test]
fn diag_cancelled_request_dialog_creates_nothing() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Viewer, &requested);
    viewer_cancelled_request_creates_nothing(&mut desk, requested.first);
}
#[test]
fn diag_cancelled_grant_dialog_is_not_a_decision() {
    let (mut desk, requested) = Desk::with_request();
    let grant = source_cancels_then_approves(&mut desk, requested.file);
    assert!(grant.is_file());
}
#[test]
fn diag_discarded_grant_preview_incorporates_nothing() {
    let (mut desk, granted) = Desk::with_grant();
    viewer_discards_grant_preview(&mut desk, &granted);
}
/// Sobre SQLCipher real: el INFO del borrado lo emite el almacén.
#[test]
fn diag_accepted_grant_and_deletion_are_one_info_each() {
    let (mut desk, granted) = Desk::disk_with_grant();
    desk.open(DesktopMode::Viewer, &granted);
    viewer_accepts_grant_and_deletes(&mut desk, granted.file);
}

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

/// Decidir con una vista ausente, distinta o caducada se rechaza con su motivo.
fn assert_ticket_rejected(desk: &mut Desk, preview_id: String, reason: &str) {
    let (view, events) = capture(|| {
        desk.attempt(Action::Decide(Decide {
            preview_id,
            approve: true,
            confirm_all: false,
            codes: false,
        }))
    });
    assert_eq!(view.error.as_deref(), Some("Vuelve a revisar la selección"));
    let events_rejected = named(&events, "consent.ticket_rejected");
    assert_eq!(events_rejected.len(), 1);
    assert_eq!(events_rejected[0]["reason"], reason);
    assert_eq!(events_rejected[0]["level"], "WARN");
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "UI_TICKET"
    );
    assert!(named(&events, "consent.decided").is_empty());
}
/// Cotejo del recibo: la discrepancia es un aviso con su código.
fn compare_reports_mismatch_and_match(desk: &mut Desk, id: &str) {
    let (view, events) = capture(|| desk.attempt(Action::Compare(Compare { id: "otro".into() })));
    assert_eq!(
        view.error.as_deref(),
        Some("Los identificadores no coinciden. Confírmalo con la fuente")
    );
    let compared = named(&events, "receipt.compared");
    assert_eq!(compared.len(), 1);
    assert_eq!(compared[0]["result"], "mismatch");
    assert_eq!(compared[0]["level"], "WARN");
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "PROTO_COMPARE_MISMATCH"
    );
    let (view, events) = capture(|| desk.attempt(Action::Compare(Compare { id: id.to_owned() })));
    assert!(view.error.is_none());
    let compared = named(&events, "receipt.compared");
    assert_eq!(compared[0]["result"], "matched");
    assert_eq!(compared[0]["level"], "INFO");
}
/// Vistas de consentimiento: ausente, distinta y caducada.
fn tickets_are_rejected_with_reason(desk: &mut Desk, request: &std::path::Path) {
    desk.unlock(DesktopMode::Source);
    assert_ticket_rejected(desk, "sin-vista".into(), "missing");
    desk.offer(request.to_owned());
    let (view, events) = capture(|| desk.attempt(Action::ChooseExchange {}));
    let issued = named(&events, "consent.ticket_issued");
    assert_eq!(issued.len(), 1);
    assert_eq!(issued[0]["purpose"], "grant");
    assert_eq!(issued[0]["level"], "DEBUG");
    let _ = preview_id(view);
    assert_ticket_rejected(desk, "otra-vista".into(), "mismatch");
    desk.offer(request.to_owned());
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    elapse(Duration::from_secs(121));
    assert_ticket_rejected(desk, ticket, "expired");
}
/// Un tipo de archivo que no corresponde al modo es un aviso.
fn wrong_exchange_kind_is_a_warning(desk: &mut Desk) {
    desk.offer(desk.file("initial.slines"));
    let (view, events) = capture(|| desk.attempt(Action::ChooseExchange {}));
    assert_eq!(
        view.error.as_deref(),
        Some("En este modo solo se abren peticiones")
    );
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
/// Decisión de consentimiento: denegar y después aprobar.
fn decisions_are_logged_once(desk: &mut Desk, request: &std::path::Path) {
    for approve in [false, true] {
        desk.offer(request.to_owned());
        let ticket = preview_id(desk.run(Action::ChooseExchange {}));
        if approve {
            desk.save_to(desk.file("grant.slines"));
        }
        let (view, events) = capture(|| {
            desk.attempt(Action::Decide(Decide {
                preview_id: ticket,
                approve,
                confirm_all: false,
                codes: false,
            }))
        });
        assert!(view.error.is_none(), "{}", view.error.unwrap_or_default());
        let decided = named(&events, "consent.decided");
        assert_eq!(decided.len(), 1);
        assert_eq!(decided[0]["approve"], approve);
        assert_eq!(decided[0]["level"], "INFO");
        assert_eq!(decided[0]["operation"], "decide");
        let export = named(&events, "delivery.export_result");
        assert_eq!(export.len(), 1);
        assert_eq!(
            export[0]["result"],
            if approve { "written" } else { "denied" }
        );
        assert_eq!(level(&events, "delivery.export_result"), ["INFO"]);
    }
}

#[test]
fn diag_consent_tickets_are_rejected_with_their_reason() {
    let (mut desk, requested) = Desk::with_request();
    tickets_are_rejected_with_reason(&mut desk, &requested.file);
}

#[test]
fn diag_receipt_comparison_reports_mismatch_and_match() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Viewer, &requested);
    compare_reports_mismatch_and_match(&mut desk, &requested.receipt_id);
}

#[test]
fn diag_exchange_of_the_other_mode_is_a_warning() {
    let (mut desk, _) = Desk::with_initial();
    desk.unlock(DesktopMode::Source);
    wrong_exchange_kind_is_a_warning(&mut desk);
}

#[test]
fn diag_consent_decisions_are_logged_once() {
    let (mut desk, requested) = Desk::with_request();
    desk.unlock(DesktopMode::Source);
    decisions_are_logged_once(&mut desk, &requested.file);
}
