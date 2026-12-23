use super::*;

/// Avisos y errores propios de la acción, sin el cierre de la operación.
fn high(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|e| e["level"] == "WARN" || e["level"] == "ERROR")
        .filter(|e| e["event_name"] != "operation.completed")
        .collect()
}
fn info_names(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .filter(|e| e["level"] == "INFO" && e["event_name"] != "operation.completed")
        .map(|e| e["event_name"].as_str().unwrap())
        .collect()
}

#[test]
fn diag_cancelled_dialogs_previews_and_duplicates_stay_truthful() {
    let _serial = crate::test_support::TEST_LOCK.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    let (id, request) = exchange_until_request(&mut c, &d, temp.path());

    // Lector: guardar la petición se cancela. No se ha creado nada.
    let (view, events) = capture(|| {
        c.dispatch(
            Action::Request {
                position: 1,
                codes: false,
            },
            &d,
        )
    });
    assert!(view.error.is_none());
    assert!(named(&events, "request.created").is_empty());
    assert_eq!(info_names(&events), ["delivery.export_result"]);
    assert_eq!(
        named(&events, "delivery.export_result")[0]["result"],
        "cancelled"
    );

    // Fuente: aprobar y cancelar el guardado no es una decisión.
    unlock(&mut c, DesktopMode::Source, &d);
    d.open.borrow_mut().push_back(request.clone());
    let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
    let (view, events) = capture(|| {
        c.dispatch(
            Action::Decide {
                preview_id: ticket,
                approve: true,
                confirm_all: false,
                codes: false,
            },
            &d,
        )
    });
    assert!(view.error.is_none());
    assert!(named(&events, "consent.decided").is_empty());
    assert_eq!(info_names(&events), ["delivery.export_result"]);
    assert_eq!(
        named(&events, "delivery.export_result")[0]["result"],
        "cancelled"
    );
    // Ahora sí se aprueba y se escribe la ampliación.
    d.open.borrow_mut().push_back(request);
    let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
    let grant = temp.path().join("grant.slines");
    d.save.borrow_mut().push_back(grant.clone());
    let (view, events) = capture(|| {
        c.dispatch(
            Action::Decide {
                preview_id: ticket,
                approve: true,
                confirm_all: false,
                codes: false,
            },
            &d,
        )
    });
    assert!(view.error.is_none());
    assert_eq!(named(&events, "consent.decided").len(), 1);

    // Lector: abrir la ampliación y descartar la vista previa no incorpora nada.
    unlock(&mut c, DesktopMode::Viewer, &d);
    run(&mut c, Action::OpenCase { id: id.clone() }, &d);
    d.open.borrow_mut().push_back(grant.clone());
    let (view, events) = capture(|| c.dispatch(Action::ChooseExchange {}, &d));
    assert!(view.error.is_none());
    assert!(named(&events, "delivery.incorporated").is_empty());
    assert!(named(&events, "delivery.accepted").is_empty());
    assert_eq!(level(&events, "delivery.previewed"), ["DEBUG"]);
    assert_eq!(info_names(&events), ["exchange.opened"]);
    assert_eq!(named(&events, "exchange.opened")[0]["kind"], "grant");
    assert!(high(&events).is_empty());
    for event in events.iter().filter(|e| e["level"] == "INFO") {
        let message = event["message"].as_str().unwrap().to_lowercase();
        assert!(!message.contains("incorporad"), "{event}");
    }
    let (_, events) = capture(|| c.dispatch(Action::Discard {}, &d));
    assert!(named(&events, "delivery.incorporated").is_empty());
    assert!(info_names(&events).is_empty());
    let stored = c.vault.as_ref().unwrap().load_viewer(&id).unwrap();
    assert!(matches!(
        stored.visible_lines()[1],
        crate::VisibleLine::Private { position: 2 }
    ));

    // Aceptarla de verdad deja un único INFO de entrega aceptada.
    d.open.borrow_mut().push_back(grant);
    let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
    let (view, events) = capture(|| c.dispatch(Action::AcceptDelivery { preview_id: ticket }, &d));
    assert!(view.error.is_none());
    assert_eq!(info_names(&events), ["delivery.accepted"]);
    assert_eq!(named(&events, "delivery.accepted")[0]["result"], "applied");
    assert_eq!(level(&events, "delivery.incorporated"), ["DEBUG"]);
    assert_eq!(level(&events, "delivery.accept_grant"), ["DEBUG"]);
    assert!(high(&events).is_empty());

    // Borrado: un único INFO, el del almacén, con las filas borradas.
    let (view, events) = capture(|| c.dispatch(Action::Delete { confirmed: true }, &d));
    assert!(view.error.is_none());
    assert_eq!(info_names(&events), ["case.delete"]);
    assert_eq!(named(&events, "case.delete")[0]["rows"], 1);
    assert_eq!(level(&events, "case.deleted"), ["DEBUG"]);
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
    envelope["delivery"] = format!("{}{flipped}{}", &delivery[..cut], &delivery[cut + 1..]).into();
    serde_json::to_vec(&envelope).unwrap()
}

#[test]
fn diag_rejected_exchange_is_not_reported_as_opened() {
    let _serial = crate::test_support::TEST_LOCK.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    exchange_until_request(&mut c, &d, temp.path());
    // Una entrega con la firma alterada supera el tipo, no la verificación.
    let tampered = temp.path().join("tampered.slines");
    std::fs::write(
        &tampered,
        tamper_signature(&temp.path().join("initial.slines")),
    )
    .unwrap();
    d.open.borrow_mut().push_back(tampered);
    let (view, events) = capture(|| c.dispatch(Action::ChooseExchange {}, &d));
    assert!(view.error.is_some());
    assert!(named(&events, "exchange.opened").is_empty());
    assert!(named(&events, "exchange.kind_rejected").is_empty());
    assert_eq!(level(&events, "signature.rejected"), ["WARN"]);
    assert!(info_names(&events).is_empty());
}

#[test]
fn diag_stored_outbox_failing_its_checks_is_one_error() {
    let _serial = crate::test_support::TEST_LOCK.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    let (id, _) = exchange_until_request(&mut c, &d, temp.path());
    unlock(&mut c, DesktopMode::Source, &d);
    let case = case_of(run(&mut c, Action::OpenCase { id }, &d));
    let operation = case.operations[0].0.clone();
    let tampered = tamper_signature(&temp.path().join("initial.slines"));
    for (bytes, step, code) in [
        (b"{}".to_vec(), "document", "PROTO_FORMAT"),
        (tampered, "verify", "PROTO_SIGNATURE"),
    ] {
        c.vault
            .as_ref()
            .unwrap()
            .test_connection()
            .execute("UPDATE outbox SET bytes=?1", [bytes])
            .unwrap();
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Retry {
                    operation: operation.clone(),
                },
                &d,
            )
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

#[test]
fn diag_consent_decision_receipt_mismatch_and_ticket_rejection() {
    let _serial = crate::test_support::TEST_LOCK.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = Controller::new(temp.path().join("vaults"));
    let (id, request) = exchange_until_request(&mut c, &d, temp.path());

    // Cotejo del recibo: la discrepancia es un aviso con su código.
    let (view, events) = capture(|| c.dispatch(Action::Compare { id: "otro".into() }, &d));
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
    let (view, events) = capture(|| c.dispatch(Action::Compare { id: id.clone() }, &d));
    assert!(view.error.is_none());
    let compared = named(&events, "receipt.compared");
    assert_eq!(compared[0]["result"], "matched");
    assert_eq!(compared[0]["level"], "INFO");

    // Vistas de consentimiento: ausente, distinta y caducada.
    unlock(&mut c, DesktopMode::Source, &d);
    let rejected = |c: &mut Controller, preview_id: String, reason: &str| {
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Decide {
                    preview_id,
                    approve: true,
                    confirm_all: false,
                    codes: false,
                },
                &d,
            )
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
    };
    rejected(&mut c, "sin-vista".into(), "missing");
    d.open.borrow_mut().push_back(request.clone());
    let (view, events) = capture(|| c.dispatch(Action::ChooseExchange {}, &d));
    let issued = named(&events, "consent.ticket_issued");
    assert_eq!(issued.len(), 1);
    assert_eq!(issued[0]["purpose"], "grant");
    assert_eq!(issued[0]["level"], "DEBUG");
    let _ = preview_id(view);
    rejected(&mut c, "otra-vista".into(), "mismatch");
    d.open.borrow_mut().push_back(request.clone());
    let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
    c.ticket.as_mut().unwrap().created = SystemTime::now() - Duration::from_secs(121);
    rejected(&mut c, ticket, "expired");

    // Un tipo de archivo que no corresponde al modo es un aviso.
    d.open
        .borrow_mut()
        .push_back(temp.path().join("initial.slines"));
    let (view, events) = capture(|| c.dispatch(Action::ChooseExchange {}, &d));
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

    // Decisión de consentimiento: denegar y después aprobar.
    for approve in [false, true] {
        d.open.borrow_mut().push_back(request.clone());
        let ticket = preview_id(run(&mut c, Action::ChooseExchange {}, &d));
        if approve {
            d.save
                .borrow_mut()
                .push_back(temp.path().join("grant.slines"));
        }
        let (view, events) = capture(|| {
            c.dispatch(
                Action::Decide {
                    preview_id: ticket,
                    approve,
                    confirm_all: false,
                    codes: false,
                },
                &d,
            )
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
