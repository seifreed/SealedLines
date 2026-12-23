//! Borrado de pánico: qué hay que confirmar y cómo sigue tras un fallo.
use super::coercible;
use crate::{
    AppError, Confirmation, Mode, VaultError,
    ports::StoreGate as _,
    session::{Wipe, WipeScope},
    test_support::MemoryGate,
};

/// Intenta borrarlo todo mientras otra sesión tiene abierta la fuente.
fn wipe_all_with_the_source_held(gate: &MemoryGate) -> Result<(), AppError> {
    gate.hold(Mode::Source, true);
    let wipe = Wipe::confirm(WipeScope::All, None, true).unwrap();
    wipe.run(gate)
}

#[test]
fn panic_wipe_without_its_confirmation_is_refused() {
    assert_eq!(
        Wipe::confirm(WipeScope::All, None, false).err(),
        Some(AppError::Unconfirmed(Confirmation::Wipe))
    );
}

#[test]
fn panic_wipe_of_the_current_store_needs_a_mode() {
    assert_eq!(
        Wipe::confirm(WipeScope::Current, None, true).err(),
        Some(AppError::ModeRequired)
    );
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
    assert!(wipe_all_with_the_source_held(&gate).is_err());
    gate.hold(Mode::Source, false);
    let wipe = Wipe::confirm(WipeScope::Current, Some(Mode::Source), true).unwrap();
    assert_eq!(wipe.run(&gate), Ok(()));
    assert!(!gate.exists(Mode::Source));
}
