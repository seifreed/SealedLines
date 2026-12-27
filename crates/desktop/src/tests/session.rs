//! Sesión: lo que el modo permite y lo que se vacía al bloquear o cambiar de modo.
use super::*;

#[test]
fn v27_viewer_mode_refuses_to_import() {
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Viewer);
    let refused = desk.attempt(pick_transcript());
    assert_eq!(refused.error, Some(Refusal::OtherMode));
    assert_eq!(refused.error_code, Some("UI_MODE"));
    assert!(desk.dialogs.filters.borrow().is_empty());
}
#[test]
fn v22_idle_session_is_locked_after_five_minutes() {
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Viewer);
    elapse(Duration::from_secs(301));
    assert!(desk.controller.view().locked);
}
#[test]
fn v22_changing_mode_clears_the_draft_and_closes_the_store() {
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Source);
    // El borrador está a la vista de la fuente antes de cambiar de modo.
    let drafted = desk.draft_of(&["PRIVATE_SENTINEL"]);
    assert!(
        serde_json::to_string(&drafted)
            .unwrap()
            .contains("PRIVATE_SENTINEL")
    );
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Viewer,
    }));
    assert!(
        !serde_json::to_string(&desk.controller.view())
            .unwrap()
            .contains("PRIVATE_SENTINEL")
    );
    assert!(!probe::has_draft(&desk.controller));
    assert!(!probe::is_open(&desk.controller));
}
/// La acción de importar no admite una ruta: el archivo lo elige la persona.
#[test]
fn v27_import_action_with_a_path_is_not_an_action() {
    assert!(
        serde_json::from_str::<Action>(r#"{"type":"import","filter":"Filtro","path":"forbidden"}"#)
            .is_err()
    );
}
/// Con un almacén abierto no se abre otro encima: hay que bloquear antes. El
/// rechazo no toca la sesión, ni siquiera con una frase que no abriría.
#[test]
fn unlock_over_an_open_store_is_refused_and_keeps_the_session() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let drafted = desk.draft_of(&["Mensaje ficticio"]);
    for phrase in [PHRASE, "otra frase sintética que no abre"] {
        let refused = desk.attempt(Action::Unlock(Unlock {
            phrase: secret(phrase),
            confirmation: None,
        }));
        assert_eq!(refused.error, Some(Refusal::LockFirst));
        assert_eq!(refused.error_code, Some("UI_STATE"));
        assert!(!refused.locked);
        assert_eq!(refused.notice, drafted.notice);
        assert!(matches!(refused.screen, Screen::Draft { .. }));
    }
    assert!(probe::is_open(&desk.controller) && probe::has_draft(&desk.controller));
}
/// Cambiar de modo con un almacén abierto lo cierra y lo dice, con el aviso
/// que cuenta también que los borradores se han descartado.
#[test]
fn changing_mode_over_an_open_store_says_it_was_closed() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let mode = DesktopMode::Viewer;
    let changed = desk.run(Action::SelectMode(SelectMode { mode }));
    assert_eq!(changed.notice, Some(Notice::Locked));
}

/// El testigo de la vigilancia de sesión empieza apagado, y lo que anota
/// una copia lo ven las demás: es el mismo que consulta el núcleo.
#[test]
fn watch_flag_starts_unset_and_is_shared_by_its_copies() {
    use sealedlines_app::ports::SessionWatch as _;
    let flag = WatchFlag::default();
    let copy = flag.clone();
    assert!(!flag.is_set() && !copy.watching());
    flag.set(true);
    assert!(flag.is_set() && copy.is_set() && copy.watching());
    copy.set(false);
    assert!(!flag.is_set() && !flag.watching());
}
