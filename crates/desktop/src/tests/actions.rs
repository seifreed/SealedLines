//! El catálogo de acciones y lo que el controlador deja al dominio.
use super::*;

/// Cada acción del catálogo, ya leída de su JSON mínimo, con su etiqueta.
fn catalogued() -> impl Iterator<Item = (usize, &'static str, Action)> {
    ACTIONS.iter().enumerate().map(|(index, (tag, json))| {
        let action: Action = serde_json::from_str(json).unwrap();
        (index, *tag, action)
    })
}

#[test]
fn diag_action_name_matches_serde_tag_for_every_variant() {
    for (_, tag, action) in catalogued() {
        assert_eq!(action.name(), tag);
    }
}
#[test]
fn diag_action_catalogue_lists_every_variant_in_order() {
    for (index, tag, action) in catalogued() {
        assert_eq!(action_index(&action), index, "{tag}");
    }
}
#[test]
fn diag_action_names_are_unique() {
    let mut names = BTreeSet::new();
    for (_, _, action) in catalogued() {
        assert!(names.insert(action.name()));
    }
    assert_eq!(names.len(), ACTIONS.len());
}
/// Solo bloquear, volver al inicio y el borrado de pánico pasan cuando el
/// adaptador no puede fiarse de lo anterior.
#[test]
fn only_lock_home_and_panic_are_protective() {
    let protective: Vec<_> = catalogued()
        .filter(|(_, _, action)| action.is_protective())
        .map(|(_, tag, _)| tag)
        .collect();
    assert_eq!(protective, ["home", "lock", "panic"]);
}

/// Fuente con un tramo de un mensaje revisado y sin aceptar.
fn reviewed_range() -> Desk {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.import(
        ".txt",
        "21/12/26, 9:15 - Iris: Mensaje ficticio\n".as_bytes(),
    );
    desk.run(Action::PrepareRange(PrepareRange { start: 1, end: 1 }));
    desk
}
fn accept(participants: bool) -> Action {
    Action::AcceptRange(AcceptRange {
        boundaries: true,
        participants,
        warnings: true,
    })
}

/// Solo el dominio comprueba las confirmaciones: su código y su texto.
#[test]
fn accept_range_without_a_confirmation_is_the_domain_rejection() {
    let mut desk = reviewed_range();
    let refused = desk.attempt(accept(false));
    assert_eq!(refused.error_code, Some("IMP_REVIEW"));
    assert_eq!(refused.error, Some(Refusal::ImportReview));
    assert!(matches!(refused.screen, Screen::Range { .. }));
}
/// Nada se ha perdido: con las tres confirmaciones el tramo se acepta.
#[test]
fn accept_range_refused_once_can_be_retried() {
    let mut desk = reviewed_range();
    desk.attempt(accept(false));
    let accepted = desk.run(accept(true));
    assert!(matches!(accepted.screen, Screen::Draft { .. }));
}
