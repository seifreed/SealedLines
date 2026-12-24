//! Grabación del recorrido completo: cada etapa ejecuta sus acciones a
//! través de la grabadora, que comprueba el contrato de cada operación.
use super::*;

fn unlock_with(recorder: &mut Recorder, desk: &mut Desk, mode: DesktopMode) {
    recorder.ok(desk, Action::SelectMode(SelectMode { mode }));
    recorder.ok(
        desk,
        Action::Unlock(Unlock {
            phrase: secret(PHRASE),
            confirmation: Some(secret(PHRASE)),
        }),
    );
}

/// Sondeo y fallos con el almacén bloqueado.
fn locked_polling_and_refusal(recorder: &mut Recorder, desk: &mut Desk) {
    recorder.ok(desk, Action::Status {});
    assert_eq!(
        recorder.act(desk, Action::Interact {}).error,
        Some(Refusal::UnlockFirst)
    );
}

/// Fuente: importación y revisión hasta congelar el tramo.
fn source_imports_and_reviews(recorder: &mut Recorder, desk: &mut Desk, chat: PathBuf) {
    unlock_with(recorder, desk, DesktopMode::Source);
    recorder.ok(desk, Action::Interact {});
    recorder.ok(desk, Action::List(List { page: 0 }));
    recorder.ok(desk, pick_transcript()); // diálogo cancelado
    desk.offer(chat);
    let view = recorder.ok(desk, pick_transcript());
    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .contains("TEXTO_CENTINELA_PRIMERO")
    );
    recorder.ok(
        desk,
        Action::ReviewPage(ReviewPage {
            page: 0,
            query: QUERY.into(),
        }),
    );
    // El archivo ya demuestra el orden de fecha: no se puede imponer otro.
    assert_eq!(
        recorder
            .act(
                desk,
                Action::SetDateOrder(SetDateOrder { day_first: false })
            )
            .error,
        Some(Refusal::ImportDateOrder)
    );
    recorder.ok(
        desk,
        Action::PrepareRange(PrepareRange { start: 2, end: 4 }),
    );
    recorder.ok(
        desk,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        }),
    );
    assert_eq!(
        recorder
            .act(desk, Action::MarkBarrier(MarkBarrier { record: 1 }))
            .error,
        Some(Refusal::NoImport)
    );
}

/// Fuente: entrega inicial, tique gastado, reintento cancelado y descarte. Devuelve el recibo y el archivo.
fn source_issues_and_retries(recorder: &mut Recorder, desk: &mut Desk) -> (String, PathBuf) {
    let ticket = preview_id(recorder.ok(
        desk,
        Action::PreviewInitial(PreviewInitial {
            label: LABEL.into(),
            slots: vec![3],
        }),
    ));
    let initial = desk.file("initial.slines");
    desk.save_to(initial.clone());
    let case = case_of(recorder.ok(
        desk,
        Action::Commit(Commit {
            preview_id: ticket.clone(),
            confirm_all: false,
            codes: false,
            file: None,
        }),
    ));
    let id = case.receipt_id.clone();
    assert!(
        recorder
            .act(
                desk,
                Action::Commit(Commit {
                    preview_id: ticket,
                    confirm_all: false,
                    codes: false,
                    file: None,
                })
            )
            .error
            .is_some()
    );
    let ticket = preview_id(recorder.ok(
        desk,
        Action::Retry(Retry {
            operation: case.operations[0].name.clone(),
        }),
    ));
    recorder.ok(
        desk,
        Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: false,
            file: None,
        }),
    ); // exportación cancelada
    recorder.ok(desk, Action::OpenCase(OpenCase { id: id.clone() }));
    source_shares_again_and_gives_up(recorder, desk);
    (id, initial)
}

/// Fuente: ofrece el tramo a otro destinatario, deja la vista sin decidir,
/// con lo que vuelve al borrador, y entonces lo descarta.
fn source_shares_again_and_gives_up(recorder: &mut Recorder, desk: &mut Desk) {
    recorder.ok(desk, Action::ShareAgain {});
    recorder.ok(
        desk,
        Action::PreviewInitial(PreviewInitial {
            label: format!("{LABEL}_segundo"),
            slots: vec![3],
        }),
    );
    let back = recorder.ok(desk, Action::CancelPreview {});
    assert!(matches!(back.screen, Screen::Draft { .. }));
    recorder.ok(desk, Action::Discard {});
}

/// Lector: entrega inicial, petición y cotejo. Devuelve el archivo de la petición.
fn viewer_accepts_requests_and_compares(
    recorder: &mut Recorder,
    desk: &mut Desk,
    initial: PathBuf,
    id: &str,
) -> PathBuf {
    unlock_with(recorder, desk, DesktopMode::Viewer);
    desk.offer(initial);
    let ticket = preview_id(recorder.ok(desk, pick_exchange()));
    let position = previous_of(&recorder.ok(
        desk,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
    ));
    let request = desk.file("request.slines");
    desk.save_to(request.clone());
    recorder.ok(
        desk,
        Action::Request(Request {
            position,
            codes: false,
            file: None,
        }),
    );
    recorder.ok(desk, Action::CancelRequest(CancelRequest { position }));
    recorder.ok(
        desk,
        Action::ReactivateRequest(ReactivateRequest { position }),
    );
    assert!(
        recorder
            .act(
                desk,
                Action::Compare(Compare {
                    id: OTHER_RECEIPT.into()
                })
            )
            .error
            .is_some()
    );
    recorder.ok(desk, Action::Compare(Compare { id: id.to_owned() }));
    request
}

/// Fuente: decisión sobre la petición. Devuelve el archivo de la ampliación.
fn source_decides(recorder: &mut Recorder, desk: &mut Desk, request: PathBuf) -> PathBuf {
    unlock_with(recorder, desk, DesktopMode::Source);
    desk.offer(request);
    let ticket = preview_id(recorder.ok(desk, pick_exchange()));
    let grant = desk.file("grant.slines");
    desk.save_to(grant.clone());
    recorder.ok(
        desk,
        Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
            file: None,
        }),
    );
    grant
}

/// Lector: ampliación, lector de códigos, borrado y bloqueo.
fn viewer_incorporates_scans_deletes_and_locks(
    recorder: &mut Recorder,
    desk: &mut Desk,
    id: &str,
    grant: PathBuf,
) {
    unlock_with(recorder, desk, DesktopMode::Viewer);
    recorder.ok(desk, Action::OpenCase(OpenCase { id: id.to_owned() }));
    desk.offer(grant);
    let ticket = preview_id(recorder.ok(desk, pick_exchange()));
    let view = recorder.ok(
        desk,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
    );
    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .contains("TEXTO_CENTINELA_SEGUNDO")
    );
    // Lector de códigos: se abre, recibe una imagen sin códigos y se cierra.
    recorder.ok(desk, Action::ScanStart {});
    recorder.ok(desk, blank_frame());
    recorder.ok(desk, Action::ScanCancel {});
    assert_eq!(
        recorder.act(desk, Action::CodesDone {}).error,
        Some(Refusal::NoCodes)
    );
    recorder.ok(desk, Action::Delete(Delete { confirmed: true }));
    recorder.ok(desk, Action::Lock {});
}

/// Ejemplo ficticio y borrado de pánico de todo lo anterior.
fn demo_and_panic(recorder: &mut Recorder, desk: &mut Desk) {
    recorder.ok(desk, open_demo());
    recorder.ok(desk, Action::DemoStep(DemoStep { approve: true }));
    recorder.ok(desk, Action::DemoStep(DemoStep { approve: true }));
    recorder.ok(
        desk,
        Action::DemoCheck(DemoCheck {
            different_receipt: false,
        }),
    );
    recorder.ok(desk, Action::DemoRecipient {});
    recorder.ok(desk, Action::Home {});

    // Borrado de pánico de todo lo anterior.
    recorder.ok(
        desk,
        Action::Panic(Panic {
            scope: WipeScope::All,
            confirmed: true,
        }),
    );
}

/// Recorre la aplicación entera sobre SQLCipher y disco reales, con cada
/// acción grabada.
pub(super) fn record_full_flow() -> FullFlow {
    let mut desk = Desk::disk_in(ROOT);
    let mut recorder = Recorder::default();
    let chat = desk.write(
        CHAT,
        "21/12/26, 9:14 - Aviso del sistema\n\
         21/12/26, 9:15 - ALIAS_CENTINELA_UNO: TEXTO_CENTINELA_PRIMERO del martes.\n\
         21/12/26, 9:16 - ALIAS_CENTINELA_UNO: TEXTO_CENTINELA_SEGUNDO del vertido.\n\
         21/12/26, 9:16 - ALIAS_CENTINELA_DOS: TEXTO_CENTINELA_TERCERO de mañana.\n"
            .as_bytes(),
    );
    locked_polling_and_refusal(&mut recorder, &mut desk);
    source_imports_and_reviews(&mut recorder, &mut desk, chat);
    let (id, initial) = source_issues_and_retries(&mut recorder, &mut desk);
    let request = viewer_accepts_requests_and_compares(&mut recorder, &mut desk, initial, &id);
    let grant = source_decides(&mut recorder, &mut desk, request);
    viewer_incorporates_scans_deletes_and_locks(&mut recorder, &mut desk, &id, grant);
    demo_and_panic(&mut recorder, &mut desk);
    FullFlow {
        recorder,
        folder: desk.temp.path().to_owned(),
    }
}
