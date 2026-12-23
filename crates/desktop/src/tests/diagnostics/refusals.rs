//! Cada rechazo deja su código estable.
use super::*;

/// La acción falla con ese código y ese motivo, que no sale en el registro. Devuelve los eventos.
fn assert_failure(desk: &mut Desk, action: Action, code: &str, refusal: Refusal) -> Vec<Value> {
    let name = action.name();
    let (view, events) = capture(|| desk.attempt(action));
    assert_eq!(view.error, Some(refusal), "{name}");
    let done = named(&events, "operation.completed");
    assert_eq!(done.len(), 1, "{name}");
    assert_eq!(done[0]["operation"], name);
    assert_eq!(done[0]["outcome"], "error", "{name}");
    assert_eq!(done[0]["error_code"], code, "{name}");
    assert_eq!(done[0]["level"], "WARN", "{name}");
    // El motivo es para la persona: al registro solo llega el código.
    let key = serde_json::to_string(&refusal).unwrap();
    assert!(!serde_json::to_string(&events).unwrap().contains(&key));
    events
}

/// Almacén bloqueado, sin modo y frases que no sirven para crear.
fn locked_and_unlock_failures(desk: &mut Desk) {
    let events = assert_failure(
        desk,
        Action::List(List { page: 0 }),
        "UI_LOCKED",
        Refusal::UnlockFirst,
    );
    let denied = named(&events, "session.guard_denied");
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0]["reason"], "locked");
    assert_eq!(denied[0]["level"], "DEBUG");
    assert_failure(
        desk,
        Action::Unlock(Unlock {
            phrase: secret("frase sintética de pruebas desktop"),
            confirmation: None,
        }),
        "UI_MODE",
        Refusal::NoMode,
    );
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Viewer,
    }));
    assert_failure(
        desk,
        Action::Unlock(Unlock {
            phrase: secret("frase sintética de pruebas desktop"),
            confirmation: None,
        }),
        "UI_CONFIRMATION",
        Refusal::RepeatPhrase,
    );
    assert_failure(
        desk,
        Action::Unlock(Unlock {
            phrase: secret("corta"),
            confirmation: Some(secret("corta")),
        }),
        "VAULT_PHRASE",
        Refusal::PHRASE_POLICY,
    );
}

/// Acción del otro modo y acciones sin expediente o sin ejemplo abierto.
fn wrong_mode_and_missing_state(desk: &mut Desk) {
    desk.unlock(DesktopMode::Viewer);
    let events = assert_failure(desk, Action::Import {}, "UI_MODE", Refusal::OtherMode);
    assert_eq!(
        named(&events, "session.guard_denied")[0]["reason"],
        "wrong_mode"
    );
    assert_failure(
        desk,
        Action::Compare(Compare { id: "x".into() }),
        "UI_STATE",
        Refusal::NoCase,
    );
    assert_failure(
        desk,
        Action::Delete(Delete { confirmed: true }),
        "UI_STATE",
        Refusal::NoCase,
    );
    assert_failure(
        desk,
        Action::DemoStep(DemoStep { approve: true }),
        "UI_STATE",
        Refusal::NoDemo,
    );
}

/// Confirmaciones incompletas, revisión sin importar y un TXT ilegible, que conserva el código tipado de la capa de importación.
fn source_confirmation_and_import_failures(desk: &mut Desk) {
    desk.unlock(DesktopMode::Source);
    assert_failure(
        desk,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: false,
            warnings: true,
        }), // Sin tramo revisado no hay nada que confirmar; con él, la falta de
        // una confirmación la rechaza el dominio (`IMP_REVIEW`).
        "UI_STATE",
        Refusal::ReviewRange,
    );
    assert_failure(
        desk,
        Action::ReviewPage(ReviewPage {
            page: usize::MAX,
            query: String::new(),
        }),
        "UI_STATE",
        Refusal::NoImport,
    );
    // Un TXT ilegible conserva el código tipado de la capa de importación.
    let broken = desk.file("roto.txt");
    std::fs::write(&broken, [0xff, 0xfe, 0x00]).unwrap();
    desk.offer(broken);
    let (view, events) = capture(|| desk.attempt(Action::Import {}));
    let code = named(&events, "operation.completed")[0]["error_code"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(code.starts_with("IMP_") || code == "APP_INPUT", "{code}");
    assert!(view.error.is_some());
}

// Cada fallo deja su código en la operación y conserva el texto que ve la
// persona, que nunca llega al registro.
#[test]
fn diag_locked_and_unlock_failures_record_their_code() {
    let mut desk = Desk::memory();
    locked_and_unlock_failures(&mut desk);
}

#[test]
fn diag_wrong_mode_and_missing_state_record_their_code() {
    let mut desk = Desk::memory();
    wrong_mode_and_missing_state(&mut desk);
}

#[test]
fn diag_confirmation_and_import_failures_record_their_code() {
    let mut desk = Desk::memory();
    source_confirmation_and_import_failures(&mut desk);
}
