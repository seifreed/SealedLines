use super::*;

// --- Borrado de pánico y frase de coacción ---

/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
const REAL: &str = "frase real sintética del escritorio";
const DURESS: &str = "frase de coacción sintética escritorio";

fn enter(c: &mut Controller, mode: DesktopMode, phrase: &str, create: bool, d: &Dialog) -> View {
    run(c, Action::SelectMode(SelectMode { mode }), d);
    c.dispatch(
        Action::Unlock(Unlock {
            phrase: secret(phrase),
            confirmation: create.then(|| secret(phrase)),
        }),
        d,
    )
}
fn stored_case() -> SourceCase {
    let mut case = SourceCase::new(
        (1..=3)
            .map(|n| FrozenLine {
                alias: "A".into(),
                text: format!("MARCADOR_PRIVADO_COACCION {n}"),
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
fn coercible(c: &mut Controller, d: &Dialog) {
    assert!(enter(c, DesktopMode::Viewer, REAL, true, d).error.is_none());
    assert!(enter(c, DesktopMode::Source, REAL, true, d).error.is_none());
    probe::store(c).save_source(&stored_case(), None).unwrap();
    run(
        c,
        Action::SetDuress(SetDuress {
            current: secret(REAL),
            phrase: secret(DURESS),
            confirmation: secret(DURESS),
        }),
        d,
    );
    run(c, Action::Lock {}, d);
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
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                e.metadata().unwrap().len(),
            )
        })
        .collect();
    files.sort();
    files
}

/// Referencia: instalación nueva creada con la frase y un desbloqueo corriente. Devuelve la vista de la creación, la del desbloqueo y sus eventos.
fn fresh_install_unlock(d: &Dialog, fresh_root: PathBuf) -> (View, View, Vec<Value>) {
    let mut fresh = disk_controller(fresh_root);
    let created = enter(&mut fresh, DesktopMode::Source, DURESS, true, d);
    assert!(created.error.is_none());
    run(&mut fresh, Action::Lock {}, d);
    run(
        &mut fresh,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Source,
        }),
        d,
    );
    let (normal, normal_events) = capture(|| {
        fresh.dispatch(
            Action::Unlock(Unlock {
                phrase: secret(DURESS),
                confirmation: None,
            }),
            d,
        )
    });
    assert!(normal.error.is_none());
    (created, normal, normal_events)
}
/// Desbloqueo con la frase de coacción de una instalación con expediente.
fn coerced_unlock(c: &mut Controller, d: &Dialog) -> (View, Vec<Value>) {
    coercible(c, d);
    let screen = run(
        c,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Source,
        }),
        d,
    );
    assert!(matches!(screen.screen, Screen::Unlock { exists: true }));
    let (coerced, coerced_events) = capture(|| {
        c.dispatch(
            Action::Unlock(Unlock {
                phrase: secret(DURESS),
                confirmation: None,
            }),
            d,
        )
    });
    (coerced, coerced_events)
}
/// La frase real ya no abre; la de coacción abre el almacén vacío y el registro sigue anotando las creaciones corrientes.
fn only_the_duress_phrase_opens_afterwards(c: &mut Controller, d: &Dialog) {
    run(c, Action::Lock {}, d);
    let view = enter(c, DesktopMode::Source, REAL, false, d);
    assert_eq!(view.error.as_deref(), Some("No se puede abrir el almacén"));
    let view = enter(c, DesktopMode::Source, DURESS, false, d);
    assert!(view.error.is_none());
    let view = run(
        c,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Viewer,
        }),
        d,
    );
    assert!(matches!(view.screen, Screen::Unlock { exists: false }));

    // Tras una coacción el registro sigue anotando las creaciones corrientes.
    let (view, events) = capture(|| {
        c.dispatch(
            Action::Unlock(Unlock {
                phrase: secret(REAL),
                confirmation: Some(secret(REAL)),
            }),
            d,
        )
    });
    assert!(view.error.is_none());
    assert_eq!(named(&events, "vault.create").len(), 1);
}

#[test]
fn duress_unlock_matches_a_normal_unlock_in_view_log_and_disk() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();

    // Referencia: instalación nueva creada con esa frase y un desbloqueo corriente.
    let fresh_root = temp.path().join("nueva");
    let (created, normal, normal_events) = fresh_install_unlock(&d, fresh_root.clone());

    let root = temp.path().join("coaccionada");
    let mut c = disk_controller(root.clone());
    let (coerced, coerced_events) = coerced_unlock(&mut c, &d);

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
            .any(|w| w == b"MARCADOR_PRIVADO")
    );

    only_the_duress_phrase_opens_afterwards(&mut c, &d);
}

#[test]
fn real_and_wrong_phrases_behave_as_before_with_a_duress_phrase_set() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let root = temp.path().join("vaults");
    let mut c = disk_controller(root.clone());
    coercible(&mut c, &d);

    // Referencia de una frase incorrecta sin frase de coacción configurada.
    let plain_root = temp.path().join("simple");
    let mut plain = disk_controller(plain_root);
    assert!(
        enter(&mut plain, DesktopMode::Source, REAL, true, &d)
            .error
            .is_none()
    );
    run(&mut plain, Action::Lock {}, &d);
    let wrong = |c: &mut Controller| {
        run(
            c,
            Action::SelectMode(SelectMode {
                mode: DesktopMode::Source,
            }),
            &d,
        );
        capture(|| {
            c.dispatch(
                Action::Unlock(Unlock {
                    phrase: secret("otra frase sintética que no abre"),
                    confirmation: None,
                }),
                &d,
            )
        })
    };
    let (expected, expected_events) = wrong(&mut plain);
    let before = listing(&root);
    let (view, events) = wrong(&mut c);
    assert_eq!(view.error.as_deref(), Some("No se puede abrir el almacén"));
    assert_eq!(view.error, expected.error);
    assert!(view.locked);
    assert_eq!(stable(&events), stable(&expected_events));
    assert_eq!(named(&events, "vault.key_rejected").len(), 1);
    assert_eq!(listing(&root), before);

    // La frase real abre el almacén con su expediente, las veces que haga falta.
    for _ in 0..2 {
        let view = enter(&mut c, DesktopMode::Source, REAL, false, &d);
        assert!(view.error.is_none());
        assert!(matches!(&view.screen, Screen::Cases { cases, .. } if cases.len() == 1));
        run(&mut c, Action::Lock {}, &d);
    }
    let view = enter(&mut c, DesktopMode::Viewer, REAL, false, &d);
    assert!(view.error.is_none());
}

#[test]
fn duress_that_cannot_finish_looks_like_a_wrong_phrase() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let root = temp.path().join("vaults");
    let mut c = disk_controller(root.clone());
    coercible(&mut c, &d);
    let plain_root = temp.path().join("simple");
    let mut plain = disk_controller(plain_root);
    assert!(
        enter(&mut plain, DesktopMode::Source, REAL, true, &d)
            .error
            .is_none()
    );
    run(&mut plain, Action::Lock {}, &d);
    run(
        &mut plain,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Source,
        }),
        &d,
    );
    let (expected, expected_events) = capture(|| {
        plain.dispatch(
            Action::Unlock(Unlock {
                phrase: secret(DURESS),
                confirmation: None,
            }),
            &d,
        )
    });

    // Otra sesión mantiene abierto el lector: su destrucción no puede completarse.
    let other = other_session(&root, sealedlines_app::Mode::Viewer);
    run(
        &mut c,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Source,
        }),
        &d,
    );
    let (view, events) = capture(|| {
        c.dispatch(
            Action::Unlock(Unlock {
                phrase: secret(DURESS),
                confirmation: None,
            }),
            &d,
        )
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
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let mut c = disk_controller(temp.path().join("vaults"));
    let set = |current: &str, phrase: &str, confirmation: &str| {
        Action::SetDuress(SetDuress {
            current: secret(current),
            phrase: secret(phrase),
            confirmation: secret(confirmation),
        })
    };
    run(
        &mut c,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Source,
        }),
        &d,
    );
    let (view, events) = capture(|| c.dispatch(set(REAL, DURESS, DURESS), &d));
    assert_eq!(view.error.as_deref(), Some("Desbloquea el almacén"));
    assert!(c.dispatch(Action::ClearDuress {}, &d).error.is_some());
    // Solo la denegación genérica por bloqueo, sin nombre de operación.
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "session.guard_denied");
    assert!(events[0].get("operation").is_none());

    assert!(
        enter(&mut c, DesktopMode::Source, REAL, true, &d)
            .error
            .is_none()
    );
    let (views, events) = capture(|| {
        [
            c.dispatch(set(REAL, DURESS, DURESS), &d),
            c.dispatch(set("otra frase sintética que no abre", DURESS, DURESS), &d),
            c.dispatch(set(REAL, REAL, REAL), &d),
            c.dispatch(set(REAL, DURESS, "otra confirmación distinta"), &d),
            c.dispatch(set(REAL, "corta", "corta"), &d),
            c.dispatch(Action::ClearDuress {}, &d),
            c.dispatch(set(REAL, DURESS, DURESS), &d),
        ]
    });
    assert!(events.is_empty(), "{events:?}");
    let errors: Vec<Option<&str>> = views.iter().map(|v| v.error.as_deref()).collect();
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
    c: &mut Controller,
    d: &Dialog,
    root: &std::path::Path,
    before: &[(String, u64)],
) {
    let (view, events) = capture(|| {
        c.dispatch(
            Action::Panic(Panic {
                scope: WipeScope::All,
                confirmed: false,
            }),
            d,
        )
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
fn wipe_current_mode_from_open_vault(
    c: &mut Controller,
    d: &Dialog,
    root: &std::path::Path,
    fresh: &Value,
) {
    let (view, events) = capture(|| c.dispatch(wipe(WipeScope::Current), d));
    assert!(view.error.is_none());
    assert_eq!(serde_json::to_value(&view).unwrap(), *fresh);
    assert!(!probe::is_open(c) && !probe::has_draft(c) && !probe::has_mode(c));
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
    let view = run(
        c,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Source,
        }),
        d,
    );
    assert!(matches!(view.screen, Screen::Unlock { exists: false }));
}
/// Desde la pantalla de bloqueo del lector, sin frase, se borra todo.
fn wipe_everything_from_lock_screen(
    c: &mut Controller,
    d: &Dialog,
    root: &std::path::Path,
    fresh: &Value,
) {
    let view = run(
        c,
        Action::SelectMode(SelectMode {
            mode: DesktopMode::Viewer,
        }),
        d,
    );
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
    let view = run(c, wipe(WipeScope::All), d);
    assert_eq!(serde_json::to_value(&view).unwrap(), *fresh);
    assert!(!root.exists());
    // Repetirlo sobre una instalación vacía no falla ni crea nada.
    run(c, wipe(WipeScope::All), d);
    assert!(!root.exists());
    let view = enter(c, DesktopMode::Viewer, DURESS, true, d);
    assert!(view.error.is_none());
    assert!(matches!(&view.screen, Screen::Cases { cases, .. } if cases.is_empty()));
}

#[test]
fn panic_wipe_from_open_vault_and_lock_screen_leaves_a_fresh_install() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let root = temp.path().join("vaults");
    let mut c = disk_controller(root.clone());
    let fresh = serde_json::to_value(c.view()).unwrap();

    // Sin modo elegido no hay «almacén actual».
    let (view, events) = capture(|| c.dispatch(wipe(WipeScope::Current), &d));
    assert_eq!(view.error.as_deref(), Some("Elige un modo"));
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "UI_MODE"
    );

    coercible(&mut c, &d);
    assert!(
        enter(&mut c, DesktopMode::Source, REAL, false, &d)
            .error
            .is_none()
    );
    draft_of(&mut c, &d, &["BORRADOR_PRIVADO"]);
    let before = listing(&root);
    assert_eq!(before.len(), 6);

    unconfirmed_wipe_changes_nothing(&mut c, &d, &root, &before);
    wipe_current_mode_from_open_vault(&mut c, &d, &root, &fresh);
    wipe_everything_from_lock_screen(&mut c, &d, &root, &fresh);
}

#[test]
fn panic_wipe_that_cannot_finish_says_so_and_can_be_repeated() {
    let _serial = sealedlines_store::test_support::TEST_LOCK.lock();
    let temp = tempfile::tempdir().unwrap();
    let d = dialogs();
    let root = temp.path().join("vaults");
    let mut c = disk_controller(root.clone());
    coercible(&mut c, &d);
    // Otra sesión mantiene abierto el lector.
    let other = other_session(&root, sealedlines_app::Mode::Viewer);
    let wipe = Action::Panic(Panic {
        scope: WipeScope::All,
        confirmed: true,
    });
    let (view, events) = capture(|| c.dispatch(wipe, &d));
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
    run(
        &mut c,
        Action::Panic(Panic {
            scope: WipeScope::All,
            confirmed: true,
        }),
        &d,
    );
    assert!(!root.exists());
}
