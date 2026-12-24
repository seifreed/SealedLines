//! Sesión: lo que el modo permite y lo que se vacía al bloquear o cambiar de modo.
use super::*;

#[test]
fn v27_viewer_mode_refuses_to_import() {
    let mut desk = Desk::memory();
    desk.unlock(DesktopMode::Viewer);
    assert!(desk.attempt(pick_transcript()).error.is_some());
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
