use super::*;

// --- Borrado de pánico y frase de coacción ---

/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
const REAL: &str = "frase real sintética del escritorio";
const DURESS: &str = "frase de coacción sintética escritorio";

fn enter(desk: &mut Desk, mode: DesktopMode, phrase: &str, create: bool) -> View {
    desk.run(Action::SelectMode(SelectMode { mode }));
    desk.attempt(Action::Unlock(Unlock {
        phrase: secret(phrase),
        confirmation: create.then(|| secret(phrase)),
    }))
}
fn stored_case() -> SourceCase {
    let mut case = SourceCase::new(
        (1..=3)
            .map(|number| FrozenLine {
                alias: "A".into(),
                text: format!("MARCADOR_PRIVADO_COACCION {number}"),
            })
            .collect(),
        "Destino ficticio".into(),
    )
    .unwrap();
    case.decide_now(case.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap();
    case
}
/// Otra sesión, ajena al controlador, con el almacén de `mode` abierto.
fn other_session(
    root: &std::path::Path,
    mode: sealedlines_app::Mode,
) -> sealedlines_app::ports::OpenStore {
    use sealedlines_app::ports::StoreGate as _;
    VaultGate::new(root.to_path_buf())
        .unlock(mode, Phrase::new(secret(REAL)).unwrap())
        .unwrap()
}
/// Fuente con un expediente y frase de coacción, lector creado, todo bloqueado.
fn coercible(desk: &mut Desk) {
    assert!(enter(desk, DesktopMode::Viewer, REAL, true).error.is_none());
    assert!(enter(desk, DesktopMode::Source, REAL, true).error.is_none());
    probe::store(&mut desk.controller)
        .save_source(&stored_case(), None)
        .unwrap();
    desk.run(Action::SetDuress(SetDuress {
        current: secret(REAL),
        phrase: secret(DURESS),
        confirmation: secret(DURESS),
    }));
    desk.run(Action::Lock {});
}
/// Evento sin lo que cambia de una ejecución a otra.
fn stable(events: &[Value]) -> Vec<Value> {
    events
        .iter()
        .cloned()
        .map(|mut event| {
            let fields = event.as_object_mut().unwrap();
            for volatile in ["timestamp", "correlation_id", "duration_ms"] {
                assert!(fields.remove(volatile).is_some() || volatile == "duration_ms");
            }
            event
        })
        .collect()
}
fn listing(root: &std::path::Path) -> Vec<(String, u64)> {
    let mut files: Vec<(String, u64)> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().to_string_lossy().into_owned(),
                entry.metadata().unwrap().len(),
            )
        })
        .collect();
    files.sort();
    files
}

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
/// Otra instalación con un almacén de fuente creado con la frase real y
/// bloqueado, sin frase de coacción: la referencia de una frase que no abre.
fn plain_install(desk: &Desk) -> Desk {
    let mut plain = desk.another_install();
    assert!(
        enter(&mut plain, DesktopMode::Source, REAL, true)
            .error
            .is_none()
    );
    plain.run(Action::Lock {});
    plain.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    plain
}
/// Desbloqueo con la frase de coacción de una instalación con expediente.
fn coerced_unlock(desk: &mut Desk) -> (View, Vec<Value>) {
    coercible(desk);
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
/// La frase real ya no abre; la de coacción abre el almacén vacío y el registro sigue anotando las creaciones corrientes.
fn only_the_duress_phrase_opens_afterwards(desk: &mut Desk) {
    desk.run(Action::Lock {});
    let view = enter(desk, DesktopMode::Source, REAL, false);
    assert_eq!(view.error.as_deref(), Some("No se puede abrir el almacén"));
    let view = enter(desk, DesktopMode::Source, DURESS, false);
    assert!(view.error.is_none());
    let view = desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Viewer,
    }));
    assert!(matches!(view.screen, Screen::Unlock { exists: false }));

    // Tras una coacción el registro sigue anotando las creaciones corrientes.
    let (view, events) = capture(|| {
        desk.attempt(Action::Unlock(Unlock {
            phrase: secret(REAL),
            confirmation: Some(secret(REAL)),
        }))
    });
    assert!(view.error.is_none());
    assert_eq!(named(&events, "vault.create").len(), 1);
}

#[test]
fn duress_unlock_matches_a_normal_unlock_in_view_log_and_disk() {
    let mut desk = Desk::disk();
    // Referencia: instalación nueva creada con esa frase y un desbloqueo corriente.
    let mut fresh = desk.another_install();
    let (created, normal, normal_events) = fresh_install_unlock(&mut fresh);
    let (root, fresh_root) = (desk.vaults(), fresh.vaults());
    let (coerced, coerced_events) = coerced_unlock(&mut desk);

    // Misma pantalla que un desbloqueo corriente y que una creación reciente.
    let json = |view: &View| serde_json::to_value(view).unwrap();
    assert_eq!(json(&coerced), json(&normal));
    assert_eq!(json(&coerced), json(&created));
    assert!(matches!(&coerced.screen, Screen::Cases { cases, .. } if cases.is_empty()));
    assert!(!coerced.locked);

    // Mismo registro, evento a evento, y ninguna palabra que lo delate.
    assert_eq!(stable(&coerced_events), stable(&normal_events));
    assert!(!named(&coerced_events, "vault.open").is_empty());
    let all = serde_json::to_string(&coerced_events)
        .unwrap()
        .to_lowercase();
    for word in ["duress", "coac", "wipe", "panic", "create", "[redacted]"] {
        assert!(!all.contains(word), "{word}");
    }

    // Mismo disco: nombres y tamaños. El lector ha desaparecido.
    assert_eq!(listing(&root), listing(&fresh_root));
    let bytes = std::fs::read(root.join("source.db")).unwrap();
    assert!(
        !bytes
            .windows(b"MARCADOR_PRIVADO".len())
            .any(|window| window == b"MARCADOR_PRIVADO")
    );

    only_the_duress_phrase_opens_afterwards(&mut desk);
}

#[test]
fn real_and_wrong_phrases_behave_as_before_with_a_duress_phrase_set() {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    coercible(&mut desk);

    // Referencia de una frase incorrecta sin frase de coacción configurada.
    let mut plain = plain_install(&desk);
    let wrong = |desk: &mut Desk| {
        desk.run(Action::SelectMode(SelectMode {
            mode: DesktopMode::Source,
        }));
        capture(|| {
            desk.attempt(Action::Unlock(Unlock {
                phrase: secret("otra frase sintética que no abre"),
                confirmation: None,
            }))
        })
    };
    let (expected, expected_events) = wrong(&mut plain);
    let before = listing(&root);
    let (view, events) = wrong(&mut desk);
    assert_eq!(view.error.as_deref(), Some("No se puede abrir el almacén"));
    assert_eq!(view.error, expected.error);
    assert!(view.locked);
    assert_eq!(stable(&events), stable(&expected_events));
    assert_eq!(named(&events, "vault.key_rejected").len(), 1);
    assert_eq!(listing(&root), before);

    // La frase real abre el almacén con su expediente, las veces que haga falta.
    for _ in 0..2 {
        let view = enter(&mut desk, DesktopMode::Source, REAL, false);
        assert!(view.error.is_none());
        assert!(matches!(&view.screen, Screen::Cases { cases, .. } if cases.len() == 1));
        desk.run(Action::Lock {});
    }
    let view = enter(&mut desk, DesktopMode::Viewer, REAL, false);
    assert!(view.error.is_none());
}

#[test]
fn duress_that_cannot_finish_looks_like_a_wrong_phrase() {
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
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    let (view, events) = capture(|| {
        desk.attempt(Action::Unlock(Unlock {
            phrase: secret(DURESS),
            confirmation: None,
        }))
    });
    assert_eq!(view.error, expected.error);
    assert!(view.locked);
    assert_eq!(stable(&events), stable(&expected_events));
    // El almacén del modo actual se destruyó aunque el otro siguiera ocupado.
    assert!(!root.join("source.db").exists());
    drop(other);
}

#[test]
fn duress_settings_leave_no_log_and_need_an_open_vault() {
    let mut desk = Desk::disk();
    let set = |current: &str, phrase: &str, confirmation: &str| {
        Action::SetDuress(SetDuress {
            current: secret(current),
            phrase: secret(phrase),
            confirmation: secret(confirmation),
        })
    };
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    let (view, events) = capture(|| desk.attempt(set(REAL, DURESS, DURESS)));
    assert_eq!(view.error.as_deref(), Some("Desbloquea el almacén"));
    assert!(desk.attempt(Action::ClearDuress {}).error.is_some());
    // Solo la denegación genérica por bloqueo, sin nombre de operación.
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "session.guard_denied");
    assert!(events[0].get("operation").is_none());

    assert!(
        enter(&mut desk, DesktopMode::Source, REAL, true)
            .error
            .is_none()
    );
    let (views, events) = capture(|| {
        [
            desk.attempt(set(REAL, DURESS, DURESS)),
            desk.attempt(set("otra frase sintética que no abre", DURESS, DURESS)),
            desk.attempt(set(REAL, REAL, REAL)),
            desk.attempt(set(REAL, DURESS, "otra confirmación distinta")),
            desk.attempt(set(REAL, "corta", "corta")),
            desk.attempt(Action::ClearDuress {}),
            desk.attempt(set(REAL, DURESS, DURESS)),
        ]
    });
    assert!(events.is_empty(), "{events:?}");
    let errors: Vec<Option<&str>> = views.iter().map(|view| view.error.as_deref()).collect();
    assert_eq!(
        errors,
        [
            None,
            Some("La frase actual del almacén no es correcta"),
            Some("La frase de coacción debe ser distinta de la frase del almacén"),
            Some("Revisa la frase y su confirmación (15 caracteres a 512 bytes)"),
            Some("Revisa la frase y su confirmación (15 caracteres a 512 bytes)"),
            None,
            None,
        ]
    );
    // Las vistas no devuelven ninguna frase.
    let shown = serde_json::to_string(&views.to_vec()).unwrap();
    assert!(!shown.contains(REAL) && !shown.contains(DURESS));
    assert!(!views[0].locked);
}

fn wipe(scope: WipeScope) -> Action {
    Action::Panic(Panic {
        scope,
        confirmed: true,
    })
}
/// Sin confirmación no se borra nada y el almacén sigue abierto.
fn unconfirmed_wipe_changes_nothing(
    desk: &mut Desk,
    root: &std::path::Path,
    before: &[(String, u64)],
) {
    let (view, events) = capture(|| {
        desk.attempt(Action::Panic(Panic {
            scope: WipeScope::All,
            confirmed: false,
        }))
    });
    assert_eq!(
        view.error.as_deref(),
        Some("Confirma el borrado para continuar")
    );
    assert!(!view.locked);
    assert_eq!(listing(root), before);
    assert_eq!(level(&events, "vault.wipe_refused"), ["WARN"]);
    assert!(named(&events, "vault.wiped").is_empty());
}
/// Con el almacén abierto se borra solo el modo actual, que vuelve a ofrecer la creación.
fn wipe_current_mode_from_open_vault(desk: &mut Desk, root: &std::path::Path, fresh: &Value) {
    let (view, events) = capture(|| desk.attempt(wipe(WipeScope::Current)));
    assert!(view.error.is_none());
    assert_eq!(serde_json::to_value(&view).unwrap(), *fresh);
    assert!(
        !probe::is_open(&desk.controller)
            && !probe::has_draft(&desk.controller)
            && !probe::has_mode(&desk.controller)
    );
    let names: Vec<String> = listing(root).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["viewer.db", "viewer.db.guard", "viewer.db.lock"]);
    assert_eq!(level(&events, "vault.wiped"), ["INFO"]);
    assert_eq!(named(&events, "vault.close").len(), 1);
    let done = named(&events, "operation.completed");
    assert_eq!(done[0]["operation"], "panic");
    assert_eq!(done[0]["outcome"], "ok");
    let all = serde_json::to_string(&events).unwrap();
    assert!(!all.contains("[redacted]") && !all.contains(".db"));

    // El modo borrado vuelve a ofrecer la creación, con cualquier frase.
    let view = desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    assert!(matches!(view.screen, Screen::Unlock { exists: false }));
}
/// Desde la pantalla de bloqueo del lector, sin frase, se borra todo.
fn wipe_everything_from_lock_screen(desk: &mut Desk, root: &std::path::Path, fresh: &Value) {
    let view = desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Viewer,
    }));
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
    let view = desk.run(wipe(WipeScope::All));
    assert_eq!(serde_json::to_value(&view).unwrap(), *fresh);
    assert!(!root.exists());
    // Repetirlo sobre una instalación vacía no falla ni crea nada.
    desk.run(wipe(WipeScope::All));
    assert!(!root.exists());
    let view = enter(desk, DesktopMode::Viewer, DURESS, true);
    assert!(view.error.is_none());
    assert!(matches!(&view.screen, Screen::Cases { cases, .. } if cases.is_empty()));
}

#[test]
fn panic_wipe_from_open_vault_and_lock_screen_leaves_a_fresh_install() {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    let fresh = serde_json::to_value(desk.controller.view()).unwrap();

    // Sin modo elegido no hay «almacén actual».
    let (view, events) = capture(|| desk.attempt(wipe(WipeScope::Current)));
    assert_eq!(view.error.as_deref(), Some("Elige un modo"));
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "UI_MODE"
    );

    coercible(&mut desk);
    assert!(
        enter(&mut desk, DesktopMode::Source, REAL, false)
            .error
            .is_none()
    );
    desk.draft_of(&["BORRADOR_PRIVADO"]);
    let before = listing(&root);
    assert_eq!(before.len(), 6);

    unconfirmed_wipe_changes_nothing(&mut desk, &root, &before);
    wipe_current_mode_from_open_vault(&mut desk, &root, &fresh);
    wipe_everything_from_lock_screen(&mut desk, &root, &fresh);
}

#[test]
fn panic_wipe_that_cannot_finish_says_so_and_can_be_repeated() {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    coercible(&mut desk);
    // Otra sesión mantiene abierto el lector.
    let other = other_session(&root, sealedlines_app::Mode::Viewer);
    let wipe = Action::Panic(Panic {
        scope: WipeScope::All,
        confirmed: true,
    });
    let (view, events) = capture(|| desk.attempt(wipe));
    assert_eq!(
        view.error.as_deref(),
        Some("El almacén está abierto en otra sesión")
    );
    assert!(matches!(view.screen, Screen::Home {}));
    assert!(named(&events, "vault.wiped").is_empty());
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "VAULT_LOCKED"
    );
    // Lo que sí pudo borrarse se borró; lo ocupado sigue intacto y abierto.
    assert!(!root.join("source.db").exists());
    assert!(other.list_cases(0).is_ok());
    drop(other);
    desk.run(Action::Panic(Panic {
        scope: WipeScope::All,
        confirmed: true,
    }));
    assert!(!root.exists());
}
