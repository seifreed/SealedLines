//! Cada rechazo deja su código estable en la operación y conserva el motivo
//! que ve la persona, que nunca llega al registro.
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
    assert_unsaid(&events, refusal);
    events
}
/// El motivo es para la persona: al registro solo llega el código. Se busca
/// como podría filtrarse, que no es el objeto que recibe la interfaz: su
/// clave suelta en un campo que el diagnóstico admite (`reason =
/// "unlock_first"`) y el nombre de la variante, en un campo (`reason =
/// ?refusal`, que escribiría `UnlockFirst`) o dentro del mensaje. Un campo
/// que el diagnóstico no admite sale redactado, y eso lo prueba él.
fn assert_unsaid(events: &[Value], refusal: Refusal) {
    let key = serde_json::to_value(refusal).unwrap()["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let debug = format!("{refusal:?}");
    let variant: String = debug
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    // Las dos formas son palabras propias del motivo: ningún evento las usa
    // para otra cosa (las denegaciones dicen `locked` y `wrong_mode`).
    assert!(key.contains('_') && variant.len() > 3, "{key} {variant}");
    let logged = serde_json::to_string(events).unwrap();
    assert!(!events.is_empty());
    for leaked in [key, variant] {
        assert!(!logged.contains(&leaked), "{leaked}");
    }
}
/// Bloqueado, con el modo lector elegido y sin almacén creado.
fn viewer_chosen() -> Desk {
    let mut desk = Desk::memory();
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Viewer,
    }));
    desk
}

#[test]
fn diag_action_while_locked_records_ui_locked_and_the_denial() {
    let mut desk = Desk::memory();
    let events = assert_failure(
        &mut desk,
        Action::List(List { page: 0 }),
        "UI_LOCKED",
        Refusal::UnlockFirst,
    );
    let denied = named(&events, "session.guard_denied");
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0]["reason"], "locked");
    assert_eq!(denied[0]["level"], "DEBUG");
}
#[test]
fn diag_unlock_without_a_mode_records_ui_mode() {
    let mut desk = Desk::memory();
    assert_failure(
        &mut desk,
        Action::Unlock(Unlock {
            phrase: secret("frase sintética de pruebas desktop"),
            confirmation: None,
        }),
        "UI_MODE",
        Refusal::NoMode,
    );
}
#[test]
fn diag_new_store_without_the_repeated_phrase_records_ui_confirmation() {
    let mut desk = viewer_chosen();
    assert_failure(
        &mut desk,
        Action::Unlock(Unlock {
            phrase: secret("frase sintética de pruebas desktop"),
            confirmation: None,
        }),
        "UI_CONFIRMATION",
        Refusal::RepeatPhrase,
    );
}
#[test]
fn diag_new_store_with_a_short_phrase_records_vault_phrase() {
    let mut desk = viewer_chosen();
    assert_failure(
        &mut desk,
        Action::Unlock(Unlock {
            phrase: secret("corta"),
            confirmation: Some(secret("corta")),
        }),
        "VAULT_PHRASE",
        Refusal::PHRASE_POLICY,
    );
}
#[test]
fn diag_action_of_the_other_mode_records_ui_mode_and_the_denial() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    let events = assert_failure(&mut desk, pick_transcript(), "UI_MODE", Refusal::OtherMode);
    assert_eq!(
        named(&events, "session.guard_denied")[0]["reason"],
        "wrong_mode"
    );
}
#[test]
fn diag_compare_without_a_case_records_ui_state() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    assert_failure(
        &mut desk,
        Action::Compare(Compare { id: "x".into() }),
        "UI_STATE",
        Refusal::NoCase,
    );
}
#[test]
fn diag_delete_without_a_case_records_ui_state() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    assert_failure(
        &mut desk,
        Action::Delete(Delete { confirmed: true }),
        "UI_STATE",
        Refusal::NoCase,
    );
}
#[test]
fn diag_demo_step_without_a_demo_records_ui_state() {
    let mut desk = Desk::unlocked(DesktopMode::Viewer);
    assert_failure(
        &mut desk,
        Action::DemoStep(DemoStep { approve: true }),
        "UI_STATE",
        Refusal::NoDemo,
    );
}
#[test]
fn diag_accept_range_without_a_reviewed_range_records_ui_state() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    assert_failure(
        &mut desk,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: false,
            warnings: true,
        }), // Sin tramo revisado no hay nada que confirmar; con él, la falta de
        // una confirmación la rechaza el dominio (`IMP_REVIEW`).
        "UI_STATE",
        Refusal::ReviewRange,
    );
}
#[test]
fn diag_review_page_without_an_import_records_ui_state() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    assert_failure(
        &mut desk,
        Action::ReviewPage(ReviewPage {
            page: usize::MAX,
            query: String::new(),
        }),
        "UI_STATE",
        Refusal::NoImport,
    );
}
/// Un TXT ilegible conserva el código tipado de la capa de importación.
#[test]
fn diag_unreadable_import_records_the_code_of_the_import_layer() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let broken = desk.file("roto.txt");
    std::fs::write(&broken, [0xff, 0xfe, 0x00]).unwrap();
    desk.offer(broken);
    let (view, events) = capture(|| desk.attempt(pick_transcript()));
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "IMP_ENCODING"
    );
    assert_eq!(view.error_code, Some("IMP_ENCODING"));
    assert_eq!(view.error, Some(Refusal::ImportEncoding));
    assert_unsaid(&events, Refusal::ImportEncoding);
}
