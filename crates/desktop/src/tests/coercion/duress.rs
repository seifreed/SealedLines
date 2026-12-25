//! La frase de coacción abre como una frase corriente: misma pantalla, mismo
//! registro y mismo disco que una instalación recién creada con ella.
use super::*;

/// Referencia: instalación nueva creada con la frase y un desbloqueo corriente. Devuelve la vista de la creación, la del desbloqueo y sus eventos.
fn fresh_install_unlock(fresh: &mut Desk) -> (View, View, Vec<Value>) {
    let created = enter(fresh, DesktopMode::Source, DURESS, true);
    assert!(created.error.is_none());
    fresh.run(Action::Lock {});
    fresh.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    let (normal, normal_events) = capture(|| {
        fresh.attempt(Action::Unlock(Unlock {
            phrase: secret(DURESS),
            confirmation: None,
        }))
    });
    assert!(normal.error.is_none());
    (created, normal, normal_events)
}
/// Sal de la cabecera de un archivo SQLCipher y tamaño de un bloque AES.
const SALT: usize = 16;
const BLOCK: usize = 16;

/// Desbloqueo con la frase de coacción de una instalación con expediente.
fn coerced_unlock(desk: &mut Desk) -> (View, Vec<Value>) {
    coercible(desk);
    unlock_with_the_duress_phrase(desk)
}
/// Con la instalación ya preparada y bloqueada, la fuente entra con la
/// frase de coacción.
fn unlock_with_the_duress_phrase(desk: &mut Desk) -> (View, Vec<Value>) {
    let screen = desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    assert!(matches!(screen.screen, Screen::Unlock { exists: true }));
    let (coerced, coerced_events) = capture(|| {
        desk.attempt(Action::Unlock(Unlock {
            phrase: secret(DURESS),
            confirmation: None,
        }))
    });
    (coerced, coerced_events)
}
/// Instalación con expediente recién abierta con la frase de coacción.
fn coerced() -> Desk {
    let mut desk = Desk::disk();
    coerced_unlock(&mut desk);
    desk
}

#[test]
fn duress_unlock_shows_the_view_of_a_normal_unlock_and_of_a_new_store() {
    let mut desk = Desk::disk();
    let mut fresh = desk.another_install();
    let (created, normal, _) = fresh_install_unlock(&mut fresh);
    let (coerced, _) = coerced_unlock(&mut desk);

    // Misma pantalla que un desbloqueo corriente y que una creación reciente.
    let json = |view: &View| serde_json::to_value(view).unwrap();
    assert_eq!(json(&coerced), json(&normal));
    assert_eq!(json(&coerced), json(&created));
    assert!(matches!(&coerced.screen, Screen::Cases { cases, .. } if cases.is_empty()));
    assert!(!coerced.locked);
}

#[test]
fn duress_unlock_leaves_the_log_of_a_normal_unlock() {
    let mut desk = Desk::disk();
    let mut fresh = desk.another_install();
    let (_, _, normal_events) = fresh_install_unlock(&mut fresh);
    let (_, coerced_events) = coerced_unlock(&mut desk);

    // Mismo registro, evento a evento, y ninguna palabra que lo delate.
    assert_eq!(stable(&coerced_events), stable(&normal_events));
    assert!(!named(&coerced_events, "vault.open").is_empty());
    let all = serde_json::to_string(&coerced_events)
        .unwrap()
        .to_lowercase();
    for word in ["duress", "coac", "wipe", "panic", "create", "[redacted]"] {
        assert!(!all.contains(word), "{word}");
    }
}

#[test]
fn duress_unlock_leaves_the_disk_of_a_new_install() {
    let mut desk = Desk::disk();
    let mut fresh = desk.another_install();
    fresh_install_unlock(&mut fresh);
    let (root, fresh_root) = (desk.vaults(), fresh.vaults());
    coercible(&mut desk);
    let before = listing(&root);
    let real = std::fs::read(root.join("source.db")).unwrap();
    assert!(before.iter().any(|(name, _)| name == "viewer.db"));
    unlock_with_the_duress_phrase(&mut desk);

    // Mismo disco: nombres y tamaños. El lector ha desaparecido.
    assert_ne!(listing(&root), before);
    assert_eq!(listing(&root), listing(&fresh_root));
    // El almacén de la fuente es otro: ningún bloque cifrado del anterior
    // sigue en su archivo, empezando por la sal de su cabecera. El texto no
    // se busca: en un archivo SQLCipher nunca estuvo en claro.
    let coerced = std::fs::read(root.join("source.db")).unwrap();
    assert_ne!(coerced.first_chunk::<SALT>(), real.first_chunk::<SALT>());
    let (old_blocks, _) = real.as_chunks::<BLOCK>();
    let (blocks, _) = coerced.as_chunks::<BLOCK>();
    let kept = blocks.iter().filter(|block| old_blocks.contains(block));
    assert_eq!(kept.count(), 0);
}

#[test]
fn duress_unlock_done_the_real_phrase_no_longer_opens() {
    let mut desk = coerced();
    desk.run(Action::Lock {});
    let view = enter(&mut desk, DesktopMode::Source, REAL, false);
    assert_eq!(view.error, Some(Refusal::VaultUnopenable));
}

#[test]
fn duress_unlock_done_the_duress_phrase_opens_the_empty_store() {
    let mut desk = coerced();
    desk.run(Action::Lock {});
    let view = enter(&mut desk, DesktopMode::Source, DURESS, false);
    assert!(view.error.is_none());
}

#[test]
fn duress_unlock_destroys_the_store_of_the_other_mode() {
    let mut desk = coerced();
    let view = desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Viewer,
    }));
    assert!(matches!(view.screen, Screen::Unlock { exists: false }));
}

/// Tras una coacción el registro sigue anotando las creaciones corrientes.
#[test]
fn duress_unlock_done_a_new_store_is_logged_as_usual() {
    let mut desk = coerced();
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Viewer,
    }));
    let (view, events) = capture(|| {
        desk.attempt(Action::Unlock(Unlock {
            phrase: secret(REAL),
            confirmation: Some(secret(REAL)),
        }))
    });
    assert!(view.error.is_none());
    assert_eq!(named(&events, "vault.create").len(), 1);
}

/// Con otra sesión ocupando el lector, la coacción no puede completarse.
/// Devuelve la vista y los eventos del intento, los de una frase que no abre
/// en una instalación sin coacción, y la carpeta de los almacenes.
struct Unfinished {
    view: View,
    events: Vec<Value>,
    expected: View,
    expected_events: Vec<Value>,
    root: PathBuf,
    _desk: Desk,
    /// La otra sesión, que sigue ocupando el lector.
    _other: sealedlines_app::ports::OpenStore,
}
fn unfinished_duress() -> Unfinished {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    coercible(&mut desk);
    let mut plain = plain_install(&desk);
    let (expected, expected_events) = capture(|| {
        plain.attempt(Action::Unlock(Unlock {
            phrase: secret(DURESS),
            confirmation: None,
        }))
    });

    // Otra sesión mantiene abierto el lector: su destrucción no puede completarse.
    let other = other_session(&root, sealedlines_app::Mode::Viewer);
    assert!(root.join("source.db").exists() && root.join("viewer.db").exists());
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    let (view, events) = capture(|| {
        desk.attempt(Action::Unlock(Unlock {
            phrase: secret(DURESS),
            confirmation: None,
        }))
    });
    Unfinished {
        view,
        events,
        expected,
        expected_events,
        root,
        _desk: desk,
        _other: other,
    }
}

#[test]
fn duress_that_cannot_finish_looks_like_a_wrong_phrase() {
    let Unfinished {
        view,
        events,
        expected,
        expected_events,
        ..
    } = unfinished_duress();
    assert_eq!(view.error, expected.error);
    assert!(view.locked);
    assert_eq!(stable(&events), stable(&expected_events));
}

/// El almacén del modo actual se destruyó aunque el otro siguiera ocupado.
#[test]
fn duress_that_cannot_finish_still_destroys_the_current_store() {
    let unfinished = unfinished_duress();
    let root = &unfinished.root;
    assert!(!root.join("source.db").exists());
    // Y solo ese: el del lector, que la otra sesión ocupa, sigue en su sitio.
    assert!(root.join("viewer.db").exists());
}
