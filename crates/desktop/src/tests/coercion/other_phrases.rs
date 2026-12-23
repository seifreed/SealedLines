//! Con una frase de coacción configurada, la frase real y una incorrecta se
//! comportan como antes.
use super::*;

/// Intenta abrir la fuente con una frase que no abre nada.
fn wrong(desk: &mut Desk) -> (View, Vec<Value>) {
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    capture(|| {
        desk.attempt(Action::Unlock(Unlock {
            phrase: secret("otra frase sintética que no abre"),
            confirmation: None,
        }))
    })
}

#[test]
fn wrong_phrase_with_a_duress_phrase_set_behaves_as_without_one() {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    coercible(&mut desk);

    // Referencia de una frase incorrecta sin frase de coacción configurada.
    let mut plain = plain_install(&desk);
    let (expected, expected_events) = wrong(&mut plain);
    let before = listing(&root);
    let (view, events) = wrong(&mut desk);
    assert_eq!(view.error, Some(Refusal::VaultUnopenable));
    assert_eq!(view.error, expected.error);
    assert!(view.locked);
    assert_eq!(stable(&events), stable(&expected_events));
    assert_eq!(named(&events, "vault.key_rejected").len(), 1);
    assert_eq!(listing(&root), before);
}

/// La frase real abre el almacén con su expediente, las veces que haga falta.
#[test]
fn real_phrase_with_a_duress_phrase_set_opens_its_case_every_time() {
    let mut desk = Desk::disk();
    coercible(&mut desk);
    for _ in 0..2 {
        let view = enter(&mut desk, DesktopMode::Source, REAL, false);
        assert!(view.error.is_none());
        assert!(matches!(&view.screen, Screen::Cases { cases, .. } if cases.len() == 1));
        desk.run(Action::Lock {});
    }
}

#[test]
fn real_phrase_with_a_duress_phrase_set_opens_the_other_mode() {
    let mut desk = Desk::disk();
    coercible(&mut desk);
    let view = enter(&mut desk, DesktopMode::Viewer, REAL, false);
    assert!(view.error.is_none());
}
