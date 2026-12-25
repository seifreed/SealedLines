//! Lo que cada acción exige antes de hacer nada: primero la sesión, después
//! lo demás. El orden lo fija la tabla de guardas, no cada método.
use super::*;

/// Acciones que valen con el almacén cerrado: el sondeo, las que cierran o
/// destruyen, elegir modo, abrir el almacén y el ejemplo ficticio.
const FREE: [&str; 10] = [
    "status",
    "home",
    "lock",
    "select_mode",
    "unlock",
    "demo",
    "demo_step",
    "demo_check",
    "demo_recipient",
    "panic",
];

/// Fuente con un expediente abierto y el plazo de inactividad ya vencido:
/// la siguiente acción encuentra el almacén cerrado.
fn idle_with_a_case_open() -> Desk {
    let (mut desk, issued) = Desk::with_initial();
    desk.open(DesktopMode::Source, &issued);
    elapse(Duration::from_secs(301));
    desk
}

/// Auditoría 7, hallazgo 2: tras el bloqueo por inactividad, borrar,
/// compartir de nuevo y repetir una salida decían «sin expediente». Toda
/// acción que necesita el almacén dice lo que pasa: está bloqueado.
#[test]
fn every_action_that_needs_the_store_answers_locked_after_the_idle_lock() {
    for (tag, json) in ACTIONS {
        if FREE.contains(&tag) {
            continue;
        }
        let mut desk = idle_with_a_case_open();
        let view = desk.attempt(serde_json::from_str(json).unwrap());
        assert_eq!(view.error_code, Some("UI_LOCKED"), "{tag}");
        assert_eq!(view.error, Some(Refusal::UnlockFirst), "{tag}");
        assert!(view.locked, "{tag}");
    }
}

/// Las que valen con el almacén cerrado no lo exigen: ninguna contesta que
/// está bloqueado.
#[test]
fn free_actions_never_answer_locked() {
    for (tag, json) in ACTIONS {
        if !FREE.contains(&tag) {
            continue;
        }
        let mut desk = idle_with_a_case_open();
        let view = desk.attempt(serde_json::from_str(json).unwrap());
        assert_ne!(view.error_code, Some("UI_LOCKED"), "{tag}");
    }
}

/// Con el almacén abierto, lo que es del otro modo se dice antes que
/// cualquier otra cosa que le falte a la acción.
#[test]
fn actions_of_the_other_mode_say_so_before_anything_else() {
    let of_source = [
        "import",
        "review_page",
        "mark_barrier",
        "set_date_order",
        "prepare_range",
        "accept_range",
        "preview_initial",
        "decide",
        "share_again",
    ];
    let of_viewer = [
        "accept_delivery",
        "request",
        "compare",
        "cancel_request",
        "reactivate_request",
    ];
    for (tag, json) in ACTIONS {
        let mode = if of_source.contains(&tag) {
            DesktopMode::Viewer
        } else if of_viewer.contains(&tag) {
            DesktopMode::Source
        } else {
            continue;
        };
        let mut desk = Desk::unlocked(mode);
        let view = desk.attempt(serde_json::from_str(json).unwrap());
        assert_eq!(view.error_code, Some("UI_MODE"), "{tag}");
        assert_eq!(view.error, Some(Refusal::OtherMode), "{tag}");
    }
}

/// Acciones que llevan a otra parte: con trabajo a medias de la fuente lo
/// dejarían en memoria sin pantalla desde la que seguir, o lo sustituirían.
const ELSEWHERE: [&str; 7] = [
    "list",
    "open_case",
    "choose_exchange",
    "scan_start",
    "retry",
    "delete",
    "share_again",
];

/// Fuente con un expediente emitido y, sobre él, un borrador a medias: el
/// tramo del expediente ofrecido a otro destinatario.
fn drafting_over_a_case() -> Desk {
    let (mut desk, issued) = Desk::with_initial();
    desk.open(DesktopMode::Source, &issued);
    let view = desk.run(Action::ShareAgain {});
    assert!(matches!(view.screen, Screen::Draft { .. }));
    desk
}

/// Auditoría 7: abrir el lector o compartir de nuevo sustituían la pantalla
/// o el borrador sin decir nada. Con trabajo a medias, lo que lleva a otra
/// parte se rechaza con su motivo y el borrador sigue en pantalla.
#[test]
fn work_in_progress_is_never_left_behind_or_replaced_silently() {
    for tag in ELSEWHERE {
        let json = ACTIONS.iter().find(|(name, _)| *name == tag).unwrap().1;
        let mut desk = drafting_over_a_case();
        let before = serde_json::to_value(desk.controller.view().screen).unwrap();
        let refused = desk.attempt(serde_json::from_str(json).unwrap());
        assert_eq!(refused.error, Some(Refusal::FinishDraft), "{tag}");
        assert_eq!(refused.error_code, Some("UI_STATE"), "{tag}");
        assert_eq!(serde_json::to_value(refused.screen).unwrap(), before);
        assert!(probe::has_draft(&desk.controller), "{tag}");
        assert!(!probe::is_scanning(&desk.controller), "{tag}");
    }
}

/// Lo mismo con la conversación recién importada, antes de ningún borrador.
#[test]
fn imported_conversation_is_work_in_progress_too() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.import(
        ".txt",
        "21/12/26, 9:15 - Iris: Mensaje ficticio\n".as_bytes(),
    );
    let refused = desk.attempt(Action::List(List { page: 0 }));
    assert_eq!(refused.error, Some(Refusal::FinishDraft));
    assert!(matches!(refused.screen, Screen::Import { .. }));
}

/// El rechazo tiene salida: descartar es de la persona, y después todo lo
/// demás vuelve a aceptarse.
#[test]
fn discarding_the_work_in_progress_lets_everything_else_through() {
    let mut desk = drafting_over_a_case();
    let listed = desk.run(Action::Discard {});
    assert!(matches!(listed.screen, Screen::Cases { .. }));
    assert!(!probe::has_draft(&desk.controller));
    desk.run(Action::ScanStart {});
    assert!(probe::is_scanning(&desk.controller));
}

/// Lo que solo cuenta para la fuente no estorba al lector, que no tiene
/// trabajo a medias: sus acciones no cambian.
#[test]
fn viewer_is_never_told_to_finish_a_draft() {
    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    desk.offer(issued.file.clone());
    desk.run(pick_exchange());
    // Las dos se aceptan, no solo «no piden terminar un borrador».
    let scanning = desk.run(Action::ScanStart {});
    assert!(matches!(scanning.screen, Screen::Scan { .. }));
    let listed = desk.run(Action::List(List { page: 0 }));
    assert!(matches!(listed.screen, Screen::Cases { .. }));
}
