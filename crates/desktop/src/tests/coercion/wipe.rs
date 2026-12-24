//! Borrado de pánico: con confirmación, del modo actual o de todo, desde el
//! almacén abierto o desde la pantalla de bloqueo.
use super::*;

fn wipe(scope: WipeScope) -> Action {
    Action::Panic(Panic {
        scope,
        confirmed: true,
    })
}

/// Instalación con los dos almacenes, frase de coacción, la fuente abierta y
/// un borrador en memoria.
struct Armed {
    desk: Desk,
    root: PathBuf,
    /// Proyección de una instalación recién abierta, antes de crear nada.
    fresh: Value,
    /// Lo que hay en la carpeta de los almacenes antes de borrar.
    before: Vec<(String, u64)>,
}
fn armed() -> Armed {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    let fresh = serde_json::to_value(desk.controller.view()).unwrap();
    coercible(&mut desk);
    assert!(
        enter(&mut desk, DesktopMode::Source, REAL, false)
            .error
            .is_none()
    );
    desk.draft_of(&["BORRADOR_PRIVADO"]);
    let before = listing(&root);
    assert_eq!(before.len(), 6);
    Armed {
        desk,
        root,
        fresh,
        before,
    }
}
/// Borra el modo actual con el almacén abierto.
fn wipe_current(desk: &mut Desk) -> (View, Vec<Value>) {
    capture(|| desk.attempt(wipe(WipeScope::Current)))
}
/// Bloquea, va a la pantalla de bloqueo del lector y, sin frase, borra todo.
fn wipe_everything_from_the_lock_screen(desk: &mut Desk) -> View {
    desk.run(Action::Lock {});
    let view = desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Viewer,
    }));
    assert!(matches!(view.screen, Screen::Unlock { exists: true }));
    desk.run(wipe(WipeScope::All))
}

/// Sin modo elegido no hay «almacén actual».
#[test]
fn panic_wipe_of_the_current_store_without_a_mode_is_refused() {
    let mut desk = Desk::disk();
    let (view, events) = capture(|| desk.attempt(wipe(WipeScope::Current)));
    assert_eq!(view.error, Some(Refusal::NoMode));
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "UI_MODE"
    );
}

/// Sin confirmación no se borra nada y el almacén sigue abierto.
#[test]
fn panic_wipe_unconfirmed_changes_nothing() {
    let Armed {
        mut desk,
        root,
        before,
        ..
    } = armed();
    let (view, events) = capture(|| {
        desk.attempt(Action::Panic(Panic {
            scope: WipeScope::All,
            confirmed: false,
        }))
    });
    assert_eq!(view.error, Some(Refusal::ConfirmWipe));
    assert!(!view.locked);
    assert_eq!(listing(&root), before);
    assert_eq!(level(&events, "vault.wipe_refused"), ["WARN"]);
    assert!(named(&events, "vault.wiped").is_empty());
}

#[test]
fn panic_wipe_of_the_current_store_returns_to_a_fresh_start() {
    let Armed {
        mut desk, fresh, ..
    } = armed();
    let (view, _) = wipe_current(&mut desk);
    assert!(view.error.is_none());
    assert_eq!(serde_json::to_value(&view).unwrap(), fresh);
    assert!(
        !probe::is_open(&desk.controller)
            && !probe::has_draft(&desk.controller)
            && !probe::has_mode(&desk.controller)
    );
}

#[test]
fn panic_wipe_of_the_current_store_leaves_the_other_mode_on_disk() {
    let Armed { mut desk, root, .. } = armed();
    wipe_current(&mut desk);
    let names: Vec<String> = listing(&root).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["viewer.db", "viewer.db.guard", "viewer.db.lock"]);
}

#[test]
fn panic_wipe_of_the_current_store_is_logged_without_paths() {
    let mut desk = armed().desk;
    let (_, events) = wipe_current(&mut desk);
    assert_eq!(level(&events, "vault.wiped"), ["INFO"]);
    assert_eq!(named(&events, "vault.close").len(), 1);
    let done = named(&events, "operation.completed");
    assert_eq!(done[0]["operation"], "panic");
    assert_eq!(done[0]["outcome"], "ok");
    let all = serde_json::to_string(&events).unwrap();
    assert!(!all.contains("[redacted]") && !all.contains(".db"));
}

/// El modo borrado vuelve a ofrecer la creación, con cualquier frase.
#[test]
fn panic_wipe_of_the_current_store_offers_to_create_it_again() {
    let mut desk = armed().desk;
    wipe_current(&mut desk);
    let view = desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    assert!(matches!(view.screen, Screen::Unlock { exists: false }));
}

/// Desde la pantalla de bloqueo del lector, sin frase, se borra todo.
#[test]
fn panic_wipe_of_everything_from_the_lock_screen_leaves_a_fresh_install() {
    let Armed {
        mut desk,
        root,
        fresh,
        ..
    } = armed();
    let view = wipe_everything_from_the_lock_screen(&mut desk);
    assert_eq!(serde_json::to_value(&view).unwrap(), fresh);
    assert!(!root.exists());
}

/// Repetirlo sobre una instalación vacía no falla ni crea nada.
#[test]
fn panic_wipe_repeated_on_an_empty_install_creates_nothing() {
    let Armed { mut desk, root, .. } = armed();
    wipe_everything_from_the_lock_screen(&mut desk);
    desk.run(wipe(WipeScope::All));
    assert!(!root.exists());
}

#[test]
fn panic_wipe_done_any_phrase_creates_an_empty_store() {
    let mut desk = armed().desk;
    wipe_everything_from_the_lock_screen(&mut desk);
    let view = enter(&mut desk, DesktopMode::Viewer, DURESS, true);
    assert!(view.error.is_none());
    assert!(matches!(&view.screen, Screen::Cases { cases, .. } if cases.is_empty()));
}

/// Borrado de todo mientras otra sesión mantiene abierto el lector.
struct Busy {
    desk: Desk,
    root: PathBuf,
    other: sealedlines_app::ports::OpenStore,
    view: View,
    events: Vec<Value>,
}
fn busy_wipe() -> Busy {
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
    Busy {
        desk,
        root,
        other,
        view,
        events,
    }
}

#[test]
fn panic_wipe_that_cannot_finish_says_so() {
    let Busy { view, events, .. } = busy_wipe();
    assert_eq!(view.error, Some(Refusal::VaultBusy));
    assert!(matches!(view.screen, Screen::Home {}));
    assert!(named(&events, "vault.wiped").is_empty());
    assert_eq!(
        named(&events, "operation.completed")[0]["error_code"],
        "VAULT_LOCKED"
    );
}

/// Lo que sí pudo borrarse se borró; lo ocupado sigue intacto y abierto.
#[test]
fn panic_wipe_that_cannot_finish_removes_what_is_free_and_keeps_what_is_busy() {
    let busy = busy_wipe();
    let (root, other) = (&busy.root, &busy.other);
    assert!(!root.join("source.db").exists());
    assert!(other.index().list_cases(0).is_ok());
}

#[test]
fn panic_wipe_that_could_not_finish_can_be_repeated() {
    let Busy {
        mut desk,
        root,
        other,
        ..
    } = busy_wipe();
    drop(other);
    desk.run(Action::Panic(Panic {
        scope: WipeScope::All,
        confirmed: true,
    }));
    assert!(!root.exists());
}
