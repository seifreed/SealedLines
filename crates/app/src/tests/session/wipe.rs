//! Borrado de pánico: qué hay que confirmar y cómo sigue tras un fallo.
use super::coercible;
use crate::{
    AppError, Confirmation, Mode, VaultError,
    ports::StoreGate as _,
    session::{Wipe, WipeScope},
    test_support::{GateCall, MemoryGate},
};
use sealedlines_diagnostics::testing::{capture, named};

/// Intenta borrarlo todo mientras otra sesión tiene abierta la fuente.
fn wipe_all_with_the_source_held(gate: &MemoryGate) -> Result<(), AppError> {
    gate.hold(Mode::Source, true);
    let wipe = Wipe::confirm(WipeScope::All, None, true).unwrap();
    wipe.run(gate)
}

#[test]
fn panic_wipe_without_its_confirmation_is_refused() {
    let (refused, events) = capture(|| Wipe::confirm(WipeScope::All, None, false).err());
    assert_eq!(refused, Some(AppError::Unconfirmed(Confirmation::Wipe)));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "vault.wipe_refused");
    assert_eq!(events[0]["level"], "WARN");
    assert_eq!(events[0]["confirmed"], false);
}

/// El borrado completado consta una vez; el que no termina, no.
#[test]
fn log_panic_wipe_is_announced_only_when_it_finishes() {
    let gate = coercible();
    let wipe = Wipe::confirm(WipeScope::All, None, true).unwrap();
    let (result, events) = capture(|| wipe.run(&gate));
    assert_eq!(result, Ok(()));
    let wiped = named(&events, "vault.wiped");
    assert_eq!(wiped.len(), 1);
    assert_eq!(wiped[0]["level"], "INFO");
    let gate = coercible();
    let (result, events) = capture(|| wipe_all_with_the_source_held(&gate));
    assert_eq!(result, Err(AppError::Vault(VaultError::Locked)));
    assert!(named(&events, "vault.wiped").is_empty());
}

#[test]
fn panic_wipe_of_the_current_store_needs_a_mode() {
    assert_eq!(
        Wipe::confirm(WipeScope::Current, None, true).err(),
        Some(AppError::ModeRequired)
    );
}

/// La carpeta de los almacenes solo se retira al borrarlos todos, y después
/// de destruirlos: borrar el del modo elegido deja la carpeta, que sigue
/// guardando el otro.
#[test]
fn panic_wipe_forgets_the_directory_only_when_it_wipes_every_store() {
    let gate = coercible();
    let wipe = Wipe::confirm(WipeScope::Current, Some(Mode::Source), true).unwrap();
    assert_eq!(wipe.run(&gate), Ok(()));
    assert_eq!(gate.take_journal(), [GateCall::Destroy(Mode::Source)]);
    let wipe = Wipe::confirm(WipeScope::All, Some(Mode::Source), true).unwrap();
    assert_eq!(wipe.run(&gate), Ok(()));
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Destroy(Mode::Source),
            GateCall::Destroy(Mode::Viewer),
            GateCall::ForgetDirectory
        ]
    );
}

/// Un borrado de todo que no termina no retira la carpeta: aún guarda lo
/// que no se pudo destruir.
#[test]
fn panic_wipe_that_does_not_finish_keeps_the_directory() {
    let gate = coercible();
    assert_eq!(
        wipe_all_with_the_source_held(&gate),
        Err(AppError::Vault(VaultError::Locked))
    );
    assert!(!gate.take_journal().contains(&GateCall::ForgetDirectory));
}

/// El fallo del primero no impidió destruir el segundo.
#[test]
fn panic_wipe_goes_on_after_a_failure_and_reports_it() {
    let gate = coercible();
    gate.hold(Mode::Source, true);
    let wipe = Wipe::confirm(WipeScope::All, None, true).unwrap();
    assert_eq!(wipe.run(&gate), Err(AppError::Vault(VaultError::Locked)));
    assert!(gate.exists(Mode::Source));
    assert!(!gate.exists(Mode::Viewer));
}

#[test]
fn panic_wipe_can_be_repeated_once_the_store_is_free() {
    let gate = coercible();
    assert_eq!(
        wipe_all_with_the_source_held(&gate),
        Err(AppError::Vault(VaultError::Locked))
    );
    gate.hold(Mode::Source, false);
    let wipe = Wipe::confirm(WipeScope::Current, Some(Mode::Source), true).unwrap();
    assert_eq!(wipe.run(&gate), Ok(()));
    assert!(!gate.exists(Mode::Source));
}

/// Lo que dice el borrado de los dos almacenes cuando el de la fuente acaba
/// con `source` y el del lector con `viewer`.
fn wipe_all_failing_with(source: VaultError, viewer: VaultError) -> Result<(), AppError> {
    let gate = coercible();
    gate.fail_destroy(Mode::Source, source);
    gate.fail_destroy(Mode::Viewer, viewer);
    Wipe::confirm(WipeScope::All, None, true)?.run(&gate)
}

/// Material que puede quedar sin destruir pesa más que un almacén que otra
/// sesión retiene, y este más que unos restos ya sobrescritos, sea cual sea
/// el orden en que fallen.
#[test]
fn panic_wipe_reports_the_gravest_failure_whatever_the_order() {
    use VaultError::{Engine, Locked, Wipe as Unfinished, WipeResidue};
    for (source, viewer, gravest) in [
        // Entre dos de igual peso queda el primero.
        (Locked, Engine, Locked),
        (Engine, Locked, Engine),
        (Unfinished, Locked, Unfinished),
        (Locked, Unfinished, Unfinished),
        (Unfinished, WipeResidue, Unfinished),
        (WipeResidue, Unfinished, Unfinished),
        (Locked, WipeResidue, Locked),
        (WipeResidue, Locked, Locked),
    ] {
        assert_eq!(
            wipe_all_failing_with(source, viewer),
            Err(AppError::Vault(gravest)),
            "{source:?} y después {viewer:?}"
        );
    }
}
