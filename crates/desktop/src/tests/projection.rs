//! La proyección decide: lo que una vista dice que se puede hacer, el núcleo
//! lo acepta; lo que dice que no, lo rechaza. Cada prueba lee el permiso de
//! la proyección y ejecuta después la acción real.
use super::*;
use crate::failure::Failure;

/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };
/// Ejecuta la acción y dice si el núcleo la aceptó.
fn accepted(desk: &mut Desk, action: Action) -> bool {
    desk.attempt(action).error.is_none()
}
/// Vuelve a abrir el expediente: la proyección del estado guardado.
fn reopened(desk: &mut Desk, id: &str) -> CaseView {
    case_of(desk.run(Action::OpenCase(OpenCase { id: id.into() })))
}
/// Posiciones del recibo y sus dos vecinas de fuera del tramo.
fn every_position(case: &CaseView) -> std::ops::RangeInclusive<u16> {
    0..=u16::try_from(case.lines.len()).unwrap() + 1
}

/// Recorre todas las posiciones y comprueba que pedir, cancelar y reactivar
/// se aceptan justo donde la proyección lo anuncia. Devuelve cuántas
/// acciones de cada clase se aceptaron.
fn permissions_are_the_decision(desk: &mut Desk, id: &str) -> [usize; 3] {
    let mut count = [0; 3];
    let positions = every_position(&reopened(desk, id));
    for position in positions.clone() {
        let case = reopened(desk, id);
        let allowed = case.requestable.contains(&position);
        let codes = true;
        assert_eq!(
            accepted(desk, Action::Request(Request { position, codes })),
            allowed,
            "pedir {position}"
        );
        count[0] += usize::from(allowed);
    }
    for position in positions.clone() {
        let case = reopened(desk, id);
        let allowed = case.cancellable.contains(&position);
        assert_eq!(
            accepted(desk, Action::CancelRequest(CancelRequest { position })),
            allowed,
            "cancelar {position}"
        );
        count[1] += usize::from(allowed);
    }
    for position in positions {
        let case = reopened(desk, id);
        let allowed = case.reactivable.contains(&position);
        assert_eq!(
            accepted(
                desk,
                Action::ReactivateRequest(ReactivateRequest { position })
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
fn previous_is_the_decision(desk: &mut Desk, id: &str) {
    let case = reopened(desk, id);
    let revealed = |position: u16| {
        case.lines.iter().any(
            |line| matches!(line, Line::Revealed { position: shown, .. } if *shown == position),
        )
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
            accepted(desk, action),
            option.request.is_some(),
            "anterior de {}",
            option.position
        );
        reopened(desk, id);
    }
}

/// Abrir un intercambio y leer códigos se aceptan solo si `can_exchange`.
fn exchange_is_the_decision(desk: &mut Desk, id: &str) -> bool {
    let allowed = reopened(desk, id).can_exchange;
    // Sin archivo elegido: lo que se comprueba es si llega a abrir el diálogo.
    assert_eq!(accepted(desk, Action::ChooseExchange {}), allowed);
    reopened(desk, id);
    assert_eq!(accepted(desk, Action::ScanStart {}), allowed);
    reopened(desk, id);
    allowed
}

/// Las salidas del lector son peticiones; mostrarlas dice lo mismo.
fn outputs_are_requests(desk: &mut Desk, case: CaseView) {
    assert_eq!(case.operation_kinds.len(), 1);
    for (operation, _) in case.operations {
        assert_eq!(case.operation_kinds[&operation], OperationKind::Request);
        let ticket = preview_id(desk.run(Action::Retry(Retry { operation })));
        let shown = desk.run(Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: true,
        }));
        frames_of(shown, OperationKind::Request);
    }
}

#[test]
fn projection_of_a_pending_request_is_the_decision() {
    let (mut desk, requested) = Desk::with_request();
    let id = requested.receipt_id;
    desk.unlock(DesktopMode::Viewer);
    let case = reopened(&mut desk, &id);
    let private = case.lines.len() - 1;
    let asked = requested.requested;
    assert_eq!(case.requests, [(asked, RequestState::Pending)]);
    assert_eq!(case.requestable.len(), private);
    assert_eq!(
        (&case.cancellable[..], &case.reactivable[..]),
        (&[asked][..], &[][..])
    );
    outputs_are_requests(&mut desk, case);
    assert!(exchange_is_the_decision(&mut desk, &id));
    previous_is_the_decision(&mut desk, &id);
    // Se piden todas las privadas, se cancelan todas y se reactivan todas.
    assert_eq!(
        permissions_are_the_decision(&mut desk, &id),
        [private, private, private]
    );
}

#[test]
fn projection_of_the_source_names_each_output_and_offers_no_requests() {
    let (mut desk, granted) = Desk::with_grant();
    desk.unlock(DesktopMode::Source);
    let source = reopened(&mut desk, &granted.receipt_id);
    assert!(source.can_exchange && source.requestable.is_empty() && source.previous.is_empty());
    // La entrega inicial lleva su nombre y lo demás amplía.
    assert_eq!(source.operations.len(), 2);
    assert_eq!(source.operation_kinds.len(), source.operations.len());
    for (operation, _) in &source.operations {
        let expected = if operation == "initial" {
            OperationKind::Initial
        } else {
            OperationKind::Grant
        };
        assert_eq!(source.operation_kinds[operation], expected);
    }
    assert!(exchange_is_the_decision(&mut desk, &source.receipt_id));
}

#[test]
fn projection_of_satisfied_and_cancelled_requests_is_the_decision() {
    let (mut desk, accepted) = Desk::with_accepted_grant();
    let id = accepted.receipt_id;
    desk.unlock(DesktopMode::Viewer);
    let case = reopened(&mut desk, &id);
    let private = case.lines.len() - 2;
    let (asked, first) = (accepted.requested, accepted.first);
    assert!(case.requests.contains(&(asked, RequestState::Satisfied)));
    assert!(!case.cancellable.contains(&asked) && !case.reactivable.contains(&asked));
    previous_is_the_decision(&mut desk, &id);
    // El 02 ya está a la vista: la anterior privada es el 01. Se pide y se cancela.
    assert_eq!(reopened(&mut desk, &id).requests.len(), 2);
    desk.run(Action::CancelRequest(CancelRequest { position: first }));
    // Una cancelada no se pide; una satisfecha ni se cancela ni se reactiva.
    assert_eq!(
        permissions_are_the_decision(&mut desk, &id),
        [private - 1, private - 1, private]
    );
}

#[test]
fn projection_with_a_mismatched_receipt_only_offers_to_cancel() {
    let (mut desk, requested) = Desk::with_request();
    let id = requested.receipt_id;
    desk.unlock(DesktopMode::Viewer);
    let private = reopened(&mut desk, &id).lines.len() - 1;
    let view = desk.attempt(Action::Compare(Compare { id: "otro".into() }));
    assert_eq!(view.error_code, Some("PROTO_COMPARE_MISMATCH"));
    let case = case_of(view);
    assert_eq!(case.comparison, Some(Comparison::Mismatch));
    assert!(!case.can_exchange && case.requestable.is_empty() && case.reactivable.is_empty());
    assert!(case.previous.iter().all(|option| option.request.is_none()));
    assert!(!exchange_is_the_decision(&mut desk, &id));
    previous_is_the_decision(&mut desk, &id);
    // Solo queda cancelar la petición pendiente.
    assert_eq!(permissions_are_the_decision(&mut desk, &id), [0, 1, 0]);
    // Con el recibo cotejado vuelve todo lo demás.
    let case = case_of(desk.run(Action::Compare(Compare { id: id.clone() })));
    assert_eq!(case.comparison, Some(Comparison::Matched));
    assert!(exchange_is_the_decision(&mut desk, &id));
    assert_eq!(reopened(&mut desk, &id).requestable.len(), private - 1);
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
        let vault = probe::store(&mut desk.controller);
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

#[test]
fn projection_phrase_limits_are_the_ones_the_core_enforces() {
    let limits = Limits::CORE;
    let refused = (limits, Some("VAULT_PHRASE"));
    let accepted = (limits, None);
    // El mínimo cuenta caracteres, no bytes.
    assert_eq!(
        create_with("ñ".repeat(limits.phrase_min_chars - 1)),
        refused
    );
    assert_eq!(create_with("ñ".repeat(limits.phrase_min_chars)), accepted);
    assert_eq!(create_with("f".repeat(limits.phrase_max_bytes)), accepted);
    assert_eq!(
        create_with("f".repeat(limits.phrase_max_bytes + 1)),
        refused
    );
}

#[test]
fn projection_label_limit_is_the_one_the_core_enforces() {
    let limits = Limits::CORE;
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Texto ficticio"]);
    let mut preview = |label: String, slots: Vec<u16>| {
        desk.attempt(Action::PreviewInitial(PreviewInitial { label, slots }))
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
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Source);
    let unreadable = desk.file("roto.txt");
    std::fs::write(&unreadable, b"\xff\xfe").unwrap();
    desk.offer(unreadable);
    let view = desk.attempt(Action::Import {});
    assert_eq!(view.help, Some(import(ImportReason::Encoding)));
    // La ayuda acompaña al fallo, no se queda en la pantalla.
    assert_eq!(desk.run(Action::Status {}).help, None);
    desk.import(".txt", &transcript(3));
    let view = desk.attempt(Action::PrepareRange(PrepareRange { start: 3, end: 9 }));
    assert_eq!((view.error_code, view.help), (Some("IMP_RANGE"), None));
}

#[test]
fn projection_import_rows_cite_lines_and_flag_invisible_text() {
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Source);
    let rows_of = |desk: &mut Desk, suffix: &str, bytes: &[u8]| {
        desk.import(suffix, bytes);
        let query = String::new();
        let Screen::Import { rows, .. } = desk
            .run(Action::ReviewPage(ReviewPage { page: 0, query }))
            .screen
        else {
            panic!("Revisión de la importación")
        };
        rows
    };
    let text = "21/12/26, 9:15 - Iris: Texto ficticio\n21/12/26, 9:16 - Iris: Con\u{200b}marca\n";
    let rows = rows_of(&mut desk, ".txt", text.as_bytes());
    let flagged: Vec<_> = rows.iter().map(|row| row.invisible).collect();
    assert_eq!(flagged, [false, true]);
    for row in &rows {
        assert_eq!(row.lines, Some((row.first_line, row.last_line)));
        assert_eq!(
            row.invisible,
            row.warnings.contains(&ImportWarning::Invisible)
        );
    }
    let telegram = include_bytes!("../../../../examples/telegram/result.json");
    let rows = rows_of(&mut desk, ".json", telegram);
    assert!(!rows.is_empty() && rows.iter().all(|row| row.lines.is_none()));
}

#[test]
fn projection_demo_marks_what_the_example_delivered_and_asked() {
    let mut desk = Desk::memory();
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
            lines.iter().any(
                |line| matches!(line, Line::Revealed { position: shown, .. } if shown == position),
            )
        };
        // Lo señalado como ya entregado está siempre a la vista.
        assert!(authorized.iter().all(shown));
        (stage, authorized, proposed)
    };
    let step = |desk: &mut Desk, approve| marks(desk.run(Action::DemoStep(DemoStep { approve })));
    let started = desk.run(Action::Demo {});
    let Screen::Demo { script, .. } = &started.screen else {
        panic!("Ejemplo ficticio")
    };
    let (delivered, requested) = (script.delivered, script.requested);
    assert_eq!(marks(started), (0, vec![], vec![]));
    assert_eq!(step(&mut desk, true), (1, vec![delivered], vec![requested]));
    // Denegada: se vuelve al principio sin nada señalado.
    assert_eq!(step(&mut desk, false), (0, vec![], vec![]));
    assert_eq!(step(&mut desk, true), (1, vec![delivered], vec![requested]));
    assert_eq!(step(&mut desk, true), (2, vec![], vec![requested]));
}

/// Importa una conversación y devuelve el código del rechazo y su motivo.
fn import_refusal(desk: &mut Desk, bytes: &[u8]) -> (Option<&'static str>, Option<Help>) {
    desk.offer(desk.write("limite.txt", bytes));
    let view = desk.attempt(Action::Import {});
    (view.error_code, view.help)
}

#[test]
fn projection_import_limits_are_the_ones_the_importer_enforces() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let limits = desk.run(Action::Status {}).limits;
    let refused = |reason| Some(Help::Import { reason });
    // Un registro por línea: el último admitido y uno más.
    let records = transcript(limits.import_max_records);
    assert_eq!(import_refusal(&mut desk, &records), (None, None));
    let one_more = transcript(limits.import_max_records + 1);
    assert_eq!(
        import_refusal(&mut desk, &one_more),
        (Some("IMP_COUNT"), refused(ImportReason::Count))
    );
    // Un solo mensaje que llena el archivo justo hasta el límite y un byte más.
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

#[test]
fn projection_marked_text_is_the_row_text_with_its_invisible_characters_named() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let chat = "21/12/26, 9:15 - Iris: Texto ficticio\n\
                21/12/26, 9:16 - Iris: Con\u{200b}marca y\u{202e}otra\u{feff}\n";
    let Screen::Import { rows, .. } = desk.import(".txt", chat.as_bytes()).screen else {
        panic!("Revisión de la importación")
    };
    let [plain, flagged] = &rows[..] else {
        panic!("Dos registros")
    };
    assert_eq!((plain.invisible, &plain.marked), (false, &None));
    let segments = flagged.marked.clone().unwrap();
    assert!(flagged.invisible);
    let text = |text: &str| Segment::Text(text.into());
    let code = |code: &str| Segment::Code(code.into());
    assert_eq!(
        segments,
        [
            text("Con"),
            code("U+200B"),
            text("marca y"),
            code("U+202E"),
            text("otra"),
            code("U+FEFF")
        ]
    );
    // Lo señalado es el mismo texto que se enseña: nada más y nada menos.
    let visible: String = segments
        .iter()
        .filter_map(|segment| match segment {
            Segment::Text(text) => Some(text.as_str()),
            Segment::Code(_) => None,
        })
        .collect();
    assert_eq!(visible, "Conmarca yotra");
    assert_eq!(flagged.text, "Con\u{200b}marca y\u{202e}otra\u{feff}");
}

#[test]
fn projection_range_bounds_are_the_ones_the_review_accepts() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let Screen::Import { bounds, total, .. } = desk.import(".txt", &transcript(7)).screen else {
        panic!("Revisión de la importación")
    };
    let Some(RangeBounds { first, last }) = bounds else {
        panic!("Extremos del tramo")
    };
    assert_eq!((first, last, total), (1, 7, 7));
    let mut prepare = |start, end| {
        desk.attempt(Action::PrepareRange(PrepareRange { start, end }))
            .error_code
    };
    assert_eq!(prepare(first, first), None);
    assert_eq!(prepare(last, last), None);
    assert_eq!(prepare(first, last), None);
    assert_eq!(prepare(first - 1, first), Some("IMP_RANGE"));
    assert_eq!(prepare(last, last + 1), Some("IMP_RANGE"));
}

#[test]
fn projection_recipient_lines_are_what_the_viewer_ends_up_reading() {
    let (mut desk, accepted) = Desk::with_accepted_grant();
    let source = desk.open(DesktopMode::Source, &accepted);
    // La fuente lo ve todo; lo que dice que ve quien recibe tiene un hueco
    // por cada posición sin autorizar y otro por cada posición de relleno.
    assert!(
        source
            .lines
            .iter()
            .all(|line| matches!(line, Line::Revealed { .. }))
    );
    assert_eq!(revealed(&source.recipient), source.authorized);
    assert_eq!(
        revealed(&source.lines),
        [accepted.first, accepted.requested, accepted.delivered]
    );
    assert_eq!(source.recipient.len(), 16);
    // Es, línea a línea, lo que el lector tiene tras verificar las entregas.
    let viewer = desk.open(DesktopMode::Viewer, &accepted);
    let json = |lines: &[Line]| serde_json::to_string(lines).unwrap();
    assert_eq!(json(&source.recipient), json(&viewer.lines));
    assert!(viewer.recipient.is_empty());
}

/// Texto de un archivo de intercambio con todo lo que lleva codificado en
/// base64url ya decodificado, capa a capa.
fn unwrapped(document: &str) -> String {
    use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
    let mut layers = vec![document.to_owned()];
    for _ in 0..3 {
        let last = layers.last().cloned().unwrap_or_default();
        let decoded: String = last
            .split(|character: char| {
                !(character.is_ascii_alphanumeric() || "-_".contains(character))
            })
            .filter_map(|token| BASE64_URL_SAFE_NO_PAD.decode(token).ok())
            .filter_map(|bytes| String::from_utf8(bytes).ok())
            .collect::<Vec<_>>()
            .join("\n");
        layers.push(decoded);
    }
    layers.join("\n")
}

#[test]
fn projection_exposure_header_fields_are_what_a_delivery_carries() {
    let (mut desk, granted) = Desk::with_grant();
    // Lo que la conversación original tenía en sus cabeceras.
    let chat = include_str!("../../../../examples/whatsapp/android.txt");
    let (date, name) = ("21/12/26", "Iris");
    assert!(chat.contains(date) && chat.contains(name));
    // Ni la entrega inicial ni la ampliación lo llevan, se mire en la capa
    // que se mire; sí llevan el texto que la fuente decidió compartir.
    for file in ["initial.slines", "grant.slines"] {
        let delivered = unwrapped(&std::fs::read_to_string(desk.file(file)).unwrap());
        assert!(
            !delivered.contains(date) && !delivered.contains(name),
            "{file}"
        );
    }
    let delivered = unwrapped(&std::fs::read_to_string(&granted.file).unwrap());
    assert!(delivered.contains("Voy a denunciar"));
    // Y eso mismo dice el informe de exposición de la fuente al compartir más.
    desk.open(DesktopMode::Source, &granted);
    desk.run(Action::ShareAgain {});
    let Screen::Preview { preview } = desk
        .run(Action::PreviewInitial(PreviewInitial {
            label: "Otro destino ficticio".into(),
            slots: vec![2, 3],
        }))
        .screen
    else {
        panic!("Vista de consentimiento")
    };
    let exposure = preview.exposure.unwrap();
    assert_eq!((exposure.total, exposure.shared), (3, 2));
    assert_eq!((exposure.dates_shared, exposure.names_shared), (0, 0));
}

#[test]
fn projection_demo_script_names_the_positions_the_example_uses() {
    let mut desk = Desk::memory();
    let walk = |view: View| {
        let notice = view.notice;
        let Screen::Demo {
            stage,
            phase,
            script,
            lines,
            proposed,
            exposure,
            ..
        } = view.screen
        else {
            panic!("Ejemplo ficticio")
        };
        // El informe cuenta los tres mensajes del tramo, nunca el relleno.
        assert_eq!(exposure.total, 3);
        (stage, phase, script, lines, proposed, notice)
    };
    // Al empezar solo está a la vista la posición entregada.
    // El lector tiene delante las dieciséis posiciones del recibo v2: el
    // resto del tramo y el relleno son huecos iguales.
    let (stage, phase, script, lines, proposed, _) = walk(desk.run(Action::Demo {}));
    assert_eq!((stage, phase), (0, DemoPhase::Delivered));
    assert_eq!(lines.len(), 16);
    assert_eq!(revealed(&lines), [script.delivered]);
    assert_eq!(
        (script.withheld.clone(), script.requested),
        (vec![script.delivered - 2], script.delivered - 1)
    );
    assert!(proposed.is_empty());
    // El lector pide justo la posición del guion.
    let step = |desk: &mut Desk, approve| desk.run(Action::DemoStep(DemoStep { approve }));
    let (stage, phase, asked, _, proposed, _) = walk(step(&mut desk, true));
    assert_eq!((stage, phase), (1, DemoPhase::Requested));
    assert_eq!(
        (asked, &proposed[..]),
        (script.clone(), &[script.requested][..])
    );
    // Concedida, lo que sigue privado es lo que el guion dice que no se entrega.
    let (stage, phase, _, lines, _, notice) = walk(step(&mut desk, true));
    assert_eq!((stage, phase), (2, DemoPhase::Granted));
    assert_eq!(lines.len(), 16);
    assert_eq!(revealed(&lines), [script.requested, script.delivered]);
    assert_eq!(
        notice,
        Some(Notice::DemoGranted {
            position: script.requested
        })
    );
}
