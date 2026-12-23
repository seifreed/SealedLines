//! La proyección decide: lo que una vista dice que se puede hacer, el núcleo
//! lo acepta; lo que dice que no, lo rechaza. Cada prueba lee el permiso de
//! la proyección y ejecuta después la acción real.
use super::*;
use crate::failure::Failure;
use sealedlines_protocol::transcript::Warning;

/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };
/// Ejecuta la acción y dice si el núcleo la aceptó.
fn accepted(c: &mut Controller, action: Action, d: &Dialog) -> bool {
    c.dispatch(action, d).error.is_none()
}
/// Vuelve a abrir el expediente: la proyección del estado guardado.
fn reopened(c: &mut Controller, id: &str, d: &Dialog) -> CaseView {
    case_of(run(c, Action::OpenCase(OpenCase { id: id.into() }), d))
}
/// Posiciones del recibo y sus dos vecinas de fuera del tramo.
fn every_position(case: &CaseView) -> std::ops::RangeInclusive<u16> {
    0..=u16::try_from(case.lines.len()).unwrap() + 1
}

/// Recorre todas las posiciones y comprueba que pedir, cancelar y reactivar
/// se aceptan justo donde la proyección lo anuncia. Devuelve cuántas
/// acciones de cada clase se aceptaron.
fn permissions_are_the_decision(c: &mut Controller, id: &str, d: &Dialog) -> [usize; 3] {
    let mut count = [0; 3];
    let positions = every_position(&reopened(c, id, d));
    for position in positions.clone() {
        let case = reopened(c, id, d);
        let allowed = case.requestable.contains(&position);
        let codes = true;
        assert_eq!(
            accepted(c, Action::Request(Request { position, codes }), d),
            allowed,
            "pedir {position}"
        );
        count[0] += usize::from(allowed);
    }
    for position in positions.clone() {
        let case = reopened(c, id, d);
        let allowed = case.cancellable.contains(&position);
        assert_eq!(
            accepted(c, Action::CancelRequest(CancelRequest { position }), d),
            allowed,
            "cancelar {position}"
        );
        count[1] += usize::from(allowed);
    }
    for position in positions {
        let case = reopened(c, id, d);
        let allowed = case.reactivable.contains(&position);
        assert_eq!(
            accepted(
                c,
                Action::ReactivateRequest(ReactivateRequest { position }),
                d
            ),
            allowed,
            "reactivar {position}"
        );
        count[2] += usize::from(allowed);
    }
    count
}

/// «Pedir el anterior»: el estado describe la posición anterior y `request`
/// solo está cuando el núcleo aceptaría la petición.
fn previous_is_the_decision(c: &mut Controller, id: &str, d: &Dialog) {
    let case = reopened(c, id, d);
    let revealed = |position: u16| {
        case.lines
            .iter()
            .any(|line| matches!(line, Line::Revealed { position: p, .. } if *p == position))
    };
    assert_eq!(
        case.previous.len(),
        case.lines
            .iter()
            .filter(|line| matches!(line, Line::Revealed { .. }))
            .count()
    );
    for option in case.previous {
        let target = option.position - 1;
        let expected = if target == 0 {
            PreviousStatus::Start
        } else if revealed(target) {
            PreviousStatus::Visible
        } else {
            PreviousStatus::Eligible
        };
        assert_eq!(option.status, expected, "anterior de {}", option.position);
        assert!(option.request.is_none_or(|position| position == target));
        let action = Action::Request(Request {
            position: target,
            codes: true,
        });
        assert_eq!(
            accepted(c, action, d),
            option.request.is_some(),
            "anterior de {}",
            option.position
        );
        reopened(c, id, d);
    }
}

/// Abrir un intercambio y leer códigos se aceptan solo si `can_exchange`.
fn exchange_is_the_decision(c: &mut Controller, id: &str, d: &Dialog) -> bool {
    let allowed = reopened(c, id, d).can_exchange;
    // Sin archivo elegido: lo que se comprueba es si llega a abrir el diálogo.
    assert_eq!(accepted(c, Action::ChooseExchange {}, d), allowed);
    reopened(c, id, d);
    assert_eq!(accepted(c, Action::ScanStart {}, d), allowed);
    reopened(c, id, d);
    allowed
}

/// La fuente concede la petición y el lector incorpora la ampliación.
fn grant_and_accept(c: &mut Controller, d: &Dialog, request: PathBuf, temp: &std::path::Path) {
    unlock(c, DesktopMode::Source, d);
    d.open.borrow_mut().push_back(request);
    let ticket = preview_id(run(c, Action::ChooseExchange {}, d));
    let grant = temp.join("grant.slines");
    d.save.borrow_mut().push_back(grant.clone());
    let source = case_of(run(
        c,
        Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
        }),
        d,
    ));
    // En la fuente, la entrega inicial lleva su nombre y lo demás amplía.
    assert!(source.can_exchange && source.requestable.is_empty() && source.previous.is_empty());
    assert_eq!(source.operation_kinds.len(), source.operations.len());
    for (operation, _) in &source.operations {
        let expected = if operation == "initial" {
            OperationKind::Initial
        } else {
            OperationKind::Grant
        };
        assert_eq!(source.operation_kinds[operation], expected);
    }
    assert!(exchange_is_the_decision(c, &source.receipt_id, d));
    unlock(c, DesktopMode::Viewer, d);
    d.open.borrow_mut().push_back(grant);
    let ticket = preview_id(run(c, Action::ChooseExchange {}, d));
    run(
        c,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
        d,
    );
}

/// Las salidas del lector son peticiones; mostrarlas dice lo mismo.
fn outputs_are_requests(c: &mut Controller, case: CaseView, d: &Dialog) {
    assert_eq!(case.operation_kinds.len(), 1);
    for (operation, _) in case.operations {
        assert_eq!(case.operation_kinds[&operation], OperationKind::Request);
        let ticket = preview_id(run(c, Action::Retry(Retry { operation }), d));
        let shown = run(
            c,
            Action::Commit(Commit {
                preview_id: ticket,
                confirm_all: false,
                codes: true,
            }),
            d,
        );
        frames_of(shown, OperationKind::Request);
    }
}

#[test]
fn projection_case_permissions_are_the_decision() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = disk_controller(temp.path().join("vaults"));
    let (id, request) = exchange_until_request(&mut c, &d, temp.path());
    let case = reopened(&mut c, &id, &d);
    let private = case.lines.len() - 1;
    assert_eq!(case.requests, [(2, RequestState::Pending)]);
    assert_eq!(case.requestable.len(), private);
    assert_eq!(
        (&case.cancellable[..], &case.reactivable[..]),
        (&[2][..], &[][..])
    );
    outputs_are_requests(&mut c, case, &d);
    assert!(exchange_is_the_decision(&mut c, &id, &d));
    previous_is_the_decision(&mut c, &id, &d);
    // Se piden todas las privadas, se cancelan todas y se reactivan todas.
    assert_eq!(
        permissions_are_the_decision(&mut c, &id, &d),
        [private, private, private]
    );
    grant_and_accept(&mut c, &d, request, temp.path());
    let case = reopened(&mut c, &id, &d);
    assert!(case.requests.contains(&(2, RequestState::Satisfied)));
    assert!(!case.cancellable.contains(&2) && !case.reactivable.contains(&2));
    previous_is_the_decision(&mut c, &id, &d);
    run(
        &mut c,
        Action::CancelRequest(CancelRequest { position: 1 }),
        &d,
    );
    // Una cancelada no se pide; una satisfecha ni se cancela ni se reactiva.
    assert_eq!(
        permissions_are_the_decision(&mut c, &id, &d),
        [private - 2, private - 2, private - 1]
    );
    // Con discrepancia en el cotejo solo queda cancelar.
    let view = c.dispatch(Action::Compare(Compare { id: "otro".into() }), &d);
    assert_eq!(view.error_code, Some("PROTO_COMPARE_MISMATCH"));
    let case = case_of(view);
    assert_eq!(case.comparison, Some(Comparison::Mismatch));
    assert!(!case.can_exchange && case.requestable.is_empty() && case.reactivable.is_empty());
    assert!(case.previous.iter().all(|option| option.request.is_none()));
    assert!(!exchange_is_the_decision(&mut c, &id, &d));
    previous_is_the_decision(&mut c, &id, &d);
    assert_eq!(
        permissions_are_the_decision(&mut c, &id, &d),
        [0, private - 1, 0]
    );
    let case = case_of(run(&mut c, Action::Compare(Compare { id: id.clone() }), &d));
    assert_eq!(case.comparison, Some(Comparison::Matched));
    assert!(exchange_is_the_decision(&mut c, &id, &d));
}

/// Conversación sintética de `count` mensajes en el formato de Android.
fn transcript(count: usize) -> Vec<u8> {
    (0..count)
        .map(|index| {
            format!(
                "21/12/26, 9:{:02} - Iris: Mensaje ficticio {index}\n",
                index % 60
            )
        })
        .collect::<String>()
        .into_bytes()
}
fn review(c: &mut Controller, page: usize, d: &Dialog) -> (usize, bool) {
    let query = String::new();
    let view = run(c, Action::ReviewPage(ReviewPage { page, query }), d);
    let Screen::Import { rows, has_next, .. } = view.screen else {
        panic!("Revisión de la importación")
    };
    (rows.len(), has_next)
}
fn listed(c: &mut Controller, page: usize, d: &Dialog) -> (usize, bool) {
    let Screen::Cases {
        cases, has_next, ..
    } = run(c, Action::List(List { page }), d).screen
    else {
        panic!("Lista de expedientes")
    };
    (cases.len(), has_next)
}

#[test]
fn projection_has_next_is_what_the_next_page_returns() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = disk_controller(temp.path().join("vaults"));
    unlock(&mut c, DesktopMode::Source, &d);
    assert_eq!(listed(&mut c, 0, &d), (0, false));
    // Una página llena justa no tiene otra detrás; con uno más, sí.
    for (total, pages) in [
        (100, [(100, false), (0, false)]),
        (101, [(100, true), (1, false)]),
    ] {
        import_file(&mut c, &d, ".txt", &transcript(total));
        for (page, expected) in pages.into_iter().enumerate() {
            assert_eq!(review(&mut c, page, &d), expected, "{total} registros");
        }
    }
    let lines = vec![FrozenLine {
        alias: "A".into(),
        text: "Texto ficticio".into(),
    }];
    for (stored, pages) in [
        (100, [(100, false), (0, false)]),
        (101, [(100, true), (1, false)]),
    ] {
        let vault = probe::store(&mut c);
        let already = vault.list_cases(0).unwrap().len();
        // Cada destinatario lleva su rótulo: el almacén no admite repetidos.
        for number in already..stored {
            let label = format!("Destino ficticio {number}");
            let mut case = SourceCase::new(lines.clone(), label).unwrap();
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
            assert_eq!(listed(&mut c, page, &d), expected, "{stored} expedientes");
        }
    }
}

#[test]
fn projection_limits_are_the_ones_the_core_enforces() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mode = DesktopMode::Source;
    let create = |root: &str, phrase: String| {
        let mut c = disk_controller(temp.path().join(root));
        let limits = run(&mut c, Action::SelectMode(SelectMode { mode }), &d).limits;
        let confirmation = Some(phrase.clone());
        let view = c.dispatch(
            Action::Unlock(Unlock {
                phrase: phrase.into(),
                confirmation: confirmation.map(Into::into),
            }),
            &d,
        );
        (c, limits, view.error_code)
    };
    let limits = Limits::CORE;
    let (_, shown, code) = create("corta", "ñ".repeat(limits.phrase_min_chars - 1));
    assert_eq!((shown, code), (limits, Some("VAULT_PHRASE")));
    let (_, _, code) = create("larga", "f".repeat(limits.phrase_max_bytes + 1));
    assert_eq!(code, Some("VAULT_PHRASE"));
    let (_, _, code) = create("maxima", "f".repeat(limits.phrase_max_bytes));
    assert_eq!(code, None);
    // El mínimo cuenta caracteres, no bytes.
    let (mut c, _, code) = create("minima", "ñ".repeat(limits.phrase_min_chars));
    assert_eq!(code, None);
    draft_of(&mut c, &d, &["Texto ficticio"]);
    let mut preview = |label: String, slots: Vec<u16>| {
        c.dispatch(Action::PreviewInitial(PreviewInitial { label, slots }), &d)
            .error_code
    };
    assert_eq!(preview("ñ".repeat(limits.label_max_chars), vec![1]), None);
    // La interfaz no valida el borrador: sin rótulo, con uno demasiado largo
    // o sin posiciones lo rechaza el núcleo, con un mensaje que lo explica.
    for (label, slots) in [
        ("ñ".repeat(limits.label_max_chars + 1), vec![1]),
        ("   ".into(), vec![1]),
        (String::new(), vec![1]),
        ("Destino ficticio".into(), vec![]),
    ] {
        assert_eq!(preview(label, slots), Some("UI_INPUT"));
    }
}

#[test]
fn projection_help_follows_the_import_read_failures() {
    let helped: Vec<_> = [
        ImportError::Input,
        ImportError::Size,
        ImportError::Encoding,
        ImportError::Header,
        ImportError::Count,
        ImportError::Range,
        ImportError::Barrier,
        ImportError::Participants,
        ImportError::Review,
        ImportError::DateOrder,
        ImportError::Json,
    ]
    .into_iter()
    .filter_map(|error| {
        // La ayuda no cambia si el fallo llega envuelto por un caso de uso.
        let wrapped = Failure::from(sealedlines_app::AppError::Import(error));
        let direct = Failure::from(error);
        assert_eq!((wrapped.help, wrapped.code), (direct.help, direct.code));
        direct.help.map(|help| (direct.code, help))
    })
    .collect();
    let import = |reason| Help::Import { reason };
    assert_eq!(
        helped,
        [
            ("IMP_INPUT", import(ImportReason::Input)),
            ("IMP_SIZE", import(ImportReason::Size)),
            ("IMP_ENCODING", import(ImportReason::Encoding)),
            ("IMP_HEADER", import(ImportReason::Header)),
            ("IMP_COUNT", import(ImportReason::Count)),
            ("IMP_JSON", import(ImportReason::Json)),
        ]
    );
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = controller();
    unlock(&mut c, DesktopMode::Source, &d);
    let unreadable = temp.path().join("roto.txt");
    std::fs::write(&unreadable, b"\xff\xfe").unwrap();
    d.open.borrow_mut().push_back(unreadable);
    let view = c.dispatch(Action::Import {}, &d);
    assert_eq!(view.help, Some(import(ImportReason::Encoding)));
    // La ayuda acompaña al fallo, no se queda en la pantalla.
    assert_eq!(run(&mut c, Action::Status {}, &d).help, None);
    import_file(&mut c, &d, ".txt", &transcript(3));
    let view = c.dispatch(Action::PrepareRange(PrepareRange { start: 3, end: 9 }), &d);
    assert_eq!((view.error_code, view.help), (Some("IMP_RANGE"), None));
}

#[test]
fn projection_import_rows_cite_lines_and_flag_invisible_text() {
    let d = dialogs();
    let mut c = controller();
    unlock(&mut c, DesktopMode::Source, &d);
    let rows_of = |c: &mut Controller, suffix: &str, bytes: &[u8]| {
        import_file(c, &d, suffix, bytes);
        let query = String::new();
        let Screen::Import { rows, .. } =
            run(c, Action::ReviewPage(ReviewPage { page: 0, query }), &d).screen
        else {
            panic!("Revisión de la importación")
        };
        rows
    };
    let text = "21/12/26, 9:15 - Iris: Texto ficticio\n21/12/26, 9:16 - Iris: Con\u{200b}marca\n";
    let rows = rows_of(&mut c, ".txt", text.as_bytes());
    let flagged: Vec<_> = rows.iter().map(|row| row.invisible).collect();
    assert_eq!(flagged, [false, true]);
    for row in &rows {
        assert_eq!(row.lines, Some((row.first_line, row.last_line)));
        assert_eq!(
            row.invisible,
            row.warnings.contains(&view::warning(&Warning::Invisible))
        );
    }
    let telegram = include_bytes!("../../../../examples/telegram/result.json");
    let rows = rows_of(&mut c, ".json", telegram);
    assert!(!rows.is_empty() && rows.iter().all(|row| row.lines.is_none()));
}

#[test]
fn projection_demo_marks_what_the_example_delivered_and_asked() {
    let d = dialogs();
    let mut c = controller();
    let marks = |view: View| {
        let Screen::Demo {
            stage,
            lines,
            authorized,
            proposed,
            ..
        } = view.screen
        else {
            panic!("Ejemplo ficticio")
        };
        let shown = |position: &u16| {
            lines
                .iter()
                .any(|line| matches!(line, Line::Revealed { position: p, .. } if p == position))
        };
        // Lo señalado como ya entregado está siempre a la vista.
        assert!(authorized.iter().all(shown));
        (stage, authorized, proposed)
    };
    let step =
        |c: &mut Controller, approve| marks(run(c, Action::DemoStep(DemoStep { approve }), &d));
    assert_eq!(marks(run(&mut c, Action::Demo {}, &d)), (0, vec![], vec![]));
    assert_eq!(step(&mut c, true), (1, vec![3], vec![2]));
    // Denegada: se vuelve al principio sin nada señalado.
    assert_eq!(step(&mut c, false), (0, vec![], vec![]));
    assert_eq!(step(&mut c, true), (1, vec![3], vec![2]));
    assert_eq!(step(&mut c, true), (2, vec![], vec![2]));
}
