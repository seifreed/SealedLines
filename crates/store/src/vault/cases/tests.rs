//! Lo que la fila de un expediente no puede llevar.
use super::*;
use crate::vault::ViewerVault;
use sealedlines_app::phrase::Phrase;
use sealedlines_diagnostics::testing::capture;

/// SQLite guarda enteros con signo: una revisión que no cabe no se guarda,
/// y consta como fallo al preparar el estado, no como fallo del motor.
#[test]
fn revision_that_does_not_fit_the_engine_is_refused_before_writing() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let temp = crate::tests::shared::private_temp();
    let phrase = Phrase::new(Zeroizing::new("frase sintética de la fila".into())).unwrap();
    let mut vault = ViewerVault::create(&temp.path().join("viewer.db"), phrase).unwrap();
    let row = CaseRow {
        id: "recibo-sintetico",
        label: None,
        revision: u64::MAX,
        state: b"{}",
    };
    let (result, events) = capture(|| vault.save(&row, None));
    assert_eq!(result, Err(VaultError::Write));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "vault.encode_failed");
    assert_eq!(events[0]["step"], "revision");
    assert_eq!(events[0]["level"], "ERROR");
    assert!(events[0].get("error_code").is_none(), "{events:?}");
    assert_eq!(vault.contains_case("recibo-sintetico"), Ok(false));
}
