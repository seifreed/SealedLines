//! Auditoría 10, B2: un borrado de pánico que no se completó consta en toda
//! proyección posterior, la pida quien la pida, hasta que otro borrado que
//! lo abarque termine bien. La respuesta del borrado fallido puede no llegar
//! a pintarse (la sesión se revoca a la vez, o la persona pide otra cosa
//! antes de leerla); el aviso no depende de ella.
use super::*;
use sealedlines_app::{Mode, ports::OpenStore};

fn select(desk: &mut Desk, mode: DesktopMode) -> View {
    desk.run(Action::SelectMode(SelectMode { mode }))
}
const UNFINISHED: Option<Notice> = Some(Notice::WipeUnfinished);

/// Instalación con los dos almacenes, bloqueada, y otra sesión que mantiene
/// abierto el del lector: ningún borrado que lo incluya puede terminar.
fn with_the_viewer_busy() -> (Desk, OpenStore) {
    let mut desk = Desk::disk();
    coercible(&mut desk);
    let other = other_session(&desk.vaults(), Mode::Viewer);
    (desk, other)
}
/// La misma, tras un borrado de todo que no pudo terminar.
fn after_an_unfinished_wipe() -> (Desk, OpenStore) {
    let (mut desk, other) = with_the_viewer_busy();
    let view = desk.attempt(wipe(WipeScope::All));
    assert_eq!(view.error, Some(Refusal::VaultBusy));
    assert_eq!(view.notice, UNFINISHED);
    (desk, other)
}

/// Lo dice la consulta de estado, que es lo que la interfaz recibe cuando
/// descartó la respuesta del borrado.
#[test]
fn unfinished_wipe_is_said_by_the_status_poll() {
    let (mut desk, _other) = after_an_unfinished_wipe();
    for _ in 0..3 {
        let view = desk.run(Action::Status {});
        assert_eq!(view.notice, UNFINISHED);
        assert!(view.locked && view.error.is_none());
    }
    assert_eq!(desk.controller.view().notice, UNFINISHED);
}

/// Ni volver al inicio, ni elegir modo, ni bloquear, ni una revocación lo
/// retiran: no es un aviso de lo que hay en pantalla.
#[test]
fn unfinished_wipe_outlives_every_action_that_replaces_a_notice() {
    let (mut desk, _other) = after_an_unfinished_wipe();
    assert_eq!(desk.run(Action::Home {}).notice, UNFINISHED);
    assert_eq!(select(&mut desk, DesktopMode::Source).notice, UNFINISHED);
    assert_eq!(desk.run(Action::Lock {}).notice, UNFINISHED);
    desk.controller.lock();
    assert_eq!(desk.controller.view().notice, UNFINISHED);
}

/// Va antes que cualquier otro aviso: abrir un almacén y bloquearlo, que
/// tienen el suyo, lo siguen diciendo.
#[test]
fn unfinished_wipe_comes_before_any_other_notice() {
    let (mut desk, _other) = after_an_unfinished_wipe();
    let opened = enter(&mut desk, DesktopMode::Source, REAL, true);
    assert!(opened.error.is_none() && !opened.locked);
    assert_eq!(opened.notice, UNFINISHED);
    assert_eq!(desk.run(Action::Lock {}).notice, UNFINISHED);
}

/// El borrado repetido que termina bien lo retira.
#[test]
fn unfinished_wipe_is_settled_by_a_wipe_that_finishes() {
    let (mut desk, other) = after_an_unfinished_wipe();
    drop(other);
    let view = desk.run(wipe(WipeScope::All));
    assert_eq!(view.notice, None);
    assert_eq!(desk.controller.view().notice, None);
    assert!(!desk.vaults().exists());
}

/// Borrar bien un solo modo no salda el borrado fallido de todo.
#[test]
fn unfinished_wipe_of_everything_is_not_settled_by_wiping_one_mode() {
    let (mut desk, _other) = after_an_unfinished_wipe();
    select(&mut desk, DesktopMode::Source);
    assert_eq!(desk.run(wipe(WipeScope::Current)).notice, UNFINISHED);
}

/// El de un modo lo salda el de ese modo, no el del otro.
#[test]
fn unfinished_wipe_of_one_mode_is_settled_by_wiping_that_mode() {
    let (mut desk, other) = with_the_viewer_busy();
    select(&mut desk, DesktopMode::Viewer);
    let failed = desk.attempt(wipe(WipeScope::Current));
    assert_eq!(failed.error, Some(Refusal::VaultBusy));
    select(&mut desk, DesktopMode::Source);
    assert_eq!(desk.run(wipe(WipeScope::Current)).notice, UNFINISHED);
    drop(other);
    select(&mut desk, DesktopMode::Viewer);
    assert_eq!(desk.run(wipe(WipeScope::Current)).notice, None);
}

/// Falla el de un modo y después el del otro: solo borrarlo todo lo salda.
#[test]
fn unfinished_wipes_of_both_modes_need_a_wipe_of_everything() {
    let (mut desk, viewer) = with_the_viewer_busy();
    let source = other_session(&desk.vaults(), Mode::Source);
    for mode in [DesktopMode::Viewer, DesktopMode::Source] {
        select(&mut desk, mode);
        assert_eq!(desk.attempt(wipe(WipeScope::Current)).notice, UNFINISHED);
    }
    drop((viewer, source));
    select(&mut desk, DesktopMode::Viewer);
    assert_eq!(desk.run(wipe(WipeScope::Current)).notice, UNFINISHED);
    assert_eq!(desk.run(wipe(WipeScope::All)).notice, None);
}

/// Un borrado rechazado antes de tocar nada no deja nada a medias.
#[test]
fn wipe_refused_before_it_starts_leaves_no_unfinished_wipe() {
    let mut desk = Desk::disk();
    let unconfirmed = desk.attempt(Action::Panic(Panic {
        scope: WipeScope::All,
        confirmed: false,
    }));
    assert_eq!(unconfirmed.error, Some(Refusal::ConfirmWipe));
    let modeless = desk.attempt(wipe(WipeScope::Current));
    assert_eq!(modeless.error, Some(Refusal::NoMode));
    assert_eq!(desk.controller.view().notice, None);
}

/// Que el mismo borrado falle dos veces no lo convierte en el de todo: lo
/// salda el de ese modo cuando por fin termina.
#[test]
fn unfinished_wipe_of_one_mode_that_fails_again_is_still_of_that_mode() {
    let (mut desk, other) = with_the_viewer_busy();
    select(&mut desk, DesktopMode::Viewer);
    for _ in 0..2 {
        let failed = desk.attempt(wipe(WipeScope::Current));
        assert_eq!(failed.error, Some(Refusal::VaultBusy));
        select(&mut desk, DesktopMode::Viewer);
    }
    drop(other);
    assert_eq!(desk.run(wipe(WipeScope::Current)).notice, None);
}

/// Con los de los dos modos sin terminar, borrar bien el último que falló
/// tampoco lo salda: queda el del otro.
#[test]
fn unfinished_wipes_of_both_modes_are_not_settled_by_the_last_one_that_failed() {
    let (mut desk, viewer) = with_the_viewer_busy();
    let source = other_session(&desk.vaults(), Mode::Source);
    for mode in [DesktopMode::Viewer, DesktopMode::Source] {
        select(&mut desk, mode);
        assert_eq!(desk.attempt(wipe(WipeScope::Current)).notice, UNFINISHED);
    }
    drop((viewer, source));
    select(&mut desk, DesktopMode::Source);
    assert_eq!(desk.run(wipe(WipeScope::Current)).notice, UNFINISHED);
}

/// El borrado de todo que termina bien salda también el de un solo modo.
#[test]
fn unfinished_wipe_of_one_mode_is_settled_by_wiping_everything() {
    let (mut desk, other) = with_the_viewer_busy();
    select(&mut desk, DesktopMode::Viewer);
    assert_eq!(desk.attempt(wipe(WipeScope::Current)).notice, UNFINISHED);
    drop(other);
    assert_eq!(desk.run(wipe(WipeScope::All)).notice, None);
    assert_eq!(desk.controller.view().notice, None);
}
