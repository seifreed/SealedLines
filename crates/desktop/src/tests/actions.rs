use super::*;

#[test]
fn diag_action_name_matches_serde_tag_for_every_variant() {
    let mut names = BTreeSet::new();
    for (index, (tag, json)) in ACTIONS.iter().enumerate() {
        let action: Action = serde_json::from_str(json).unwrap();
        assert_eq!(action.name(), *tag);
        assert_eq!(action_index(&action), index, "{tag}");
        assert!(names.insert(action.name()));
    }
    assert_eq!(names.len(), ACTIONS.len());
}

#[test]
fn every_action_reaches_its_family() {
    use crate::routing::Routed;
    for (name, json) in ACTIONS {
        let action: Action = serde_json::from_str(json).unwrap();
        assert!(Routed::try_from(action).is_ok(), "{name}");
    }
}

#[test]
fn accept_range_without_a_confirmation_is_the_domain_rejection_and_can_be_retried() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let (c, d, _) = desk.parts();
    import_file(
        c,
        d,
        ".txt",
        "21/12/26, 9:15 - Iris: Mensaje ficticio\n".as_bytes(),
    );
    run(c, Action::PrepareRange { start: 1, end: 1 }, d);
    let accept = |participants| Action::AcceptRange {
        boundaries: true,
        participants,
        warnings: true,
    };
    // Solo el dominio comprueba las confirmaciones: su código y su texto.
    let refused = c.dispatch(accept(false), d);
    assert_eq!(refused.error_code, Some("IMP_REVIEW"));
    assert_eq!(
        refused.error.as_deref(),
        Some(ImportError::Review.message())
    );
    assert!(matches!(refused.screen, Screen::Range { .. }));
    // Nada se ha perdido: con las tres confirmaciones el tramo se acepta.
    let accepted = run(c, accept(true), d);
    assert!(matches!(accepted.screen, Screen::Draft { .. }));
}
