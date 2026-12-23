//! Registro de lo que el almacén rechaza o no encuentra: modo, expediente ausente, creación y apertura.
use super::*;

/// Eventos de cinco operaciones sobre un almacén de la fuente vacío: exigir
/// el otro modo, borrar sin confirmar, cargar y borrar un expediente ausente
/// y listar.
fn refused_and_absent_events() -> Vec<Value> {
    let (_temp, _path, mut vault) = source_vault();
    let ((), events) = capture(|| {
        assert_eq!(vault.require(Mode::Viewer), Err(VaultError::Mode));
        assert_eq!(
            vault.delete_case_with("ausente", false),
            Err(AppError::Unconfirmed(Confirmation::DeleteCase))
        );
        assert!(vault.load_source("ausente").is_err());
        vault.delete_case_with("ausente", true).unwrap();
        assert!(vault.list_cases(0).unwrap().is_empty());
    });
    events
}

#[test]
fn log_refused_and_absent_operations_raise_no_error_and_announce_nothing() {
    let _serial = TEST_LOCK.lock();
    let events = refused_and_absent_events();
    assert_clean(&events);
    assert_eq!(at_level(&events, "ERROR"), 0);
    assert_eq!(at_level(&events, "INFO"), 0);
}

#[test]
fn log_mode_mismatch_is_a_warning_with_the_mode_of_the_store() {
    let _serial = TEST_LOCK.lock();
    let events = refused_and_absent_events();
    let mismatch = named(&events, "vault.mode_mismatch");
    assert_eq!(mismatch[0]["level"], "WARN");
    assert_eq!(mismatch[0]["mode"], "source");
}

#[test]
fn log_unconfirmed_delete_is_refused_saying_it_was_not_confirmed() {
    let _serial = TEST_LOCK.lock();
    let events = refused_and_absent_events();
    assert_eq!(named(&events, "case.delete_refused")[0]["confirmed"], false);
}

/// Cargar y borrar un caso ausente: dos avisos y ningún borrado anunciado.
#[test]
fn log_loading_and_deleting_an_absent_case_are_two_warnings_and_no_deletion() {
    let _serial = TEST_LOCK.lock();
    let events = refused_and_absent_events();
    let absent = named(&events, "case.not_found");
    assert_eq!(absent.len(), 2);
    assert_eq!(absent[0]["level"], "WARN");
    assert_eq!(absent[1]["level"], "WARN");
    assert_eq!(absent[1]["step"], "delete");
    assert!(named(&events, "case.delete").is_empty());
}

#[test]
fn log_listing_an_empty_store_is_a_trace_event_with_its_count() {
    let _serial = TEST_LOCK.lock();
    let events = refused_and_absent_events();
    let listed = named(&events, "case.list");
    assert_eq!(listed[0]["level"], "TRACE");
    assert_eq!(listed[0]["count"], 0);
}

/// Tres rechazos sobre un almacén de la fuente cerrado: crearlo otra vez,
/// abrir uno ausente y abrirlo en el otro modo. Devuelve lo que dijo el
/// último y los eventos de los tres.
fn create_and_open_rejections() -> (Result<(), VaultError>, Vec<Value>) {
    let (temp, path, vault) = source_vault();
    vault.lock();
    let (root, path) = (temp.path(), path.as_path());
    capture(|| {
        assert_eq!(
            Vault::create(path, Mode::Source, phrase()).map(|_| ()),
            Err(VaultError::Exists)
        );
        assert_eq!(
            Vault::unlock(&root.join("ausente.db"), Mode::Source, phrase()).map(|_| ()),
            Err(VaultError::Open)
        );
        Vault::unlock(path, Mode::Viewer, phrase()).map(|_| ())
    })
}

#[test]
fn log_create_and_open_rejections_are_one_warning_each() {
    let _serial = TEST_LOCK.lock();
    let (_, events) = create_and_open_rejections();
    assert_clean(&events);
    assert_eq!(events.len(), 3, "{events:?}");
    assert_eq!(at_level(&events, "WARN"), 3);
}

#[test]
fn log_create_over_an_existing_store_is_rejected_with_code_and_kind() {
    let _serial = TEST_LOCK.lock();
    let (_, events) = create_and_open_rejections();
    let refused = named(&events, "vault.create_rejected");
    assert_eq!(refused[0]["error_code"], "VAULT_EXISTS");
    assert_eq!(refused[0]["error_type"], "AlreadyExists");
}

#[test]
fn log_open_of_a_missing_store_is_rejected_with_reason_and_kind() {
    let _serial = TEST_LOCK.lock();
    let (_, events) = create_and_open_rejections();
    let rejected = named(&events, "vault.open_rejected");
    assert_eq!(rejected[0]["reason"], "metadata");
    assert_eq!(rejected[0]["error_type"], "NotFound");
}

#[test]
fn log_open_in_the_other_mode_is_rejected_with_reason_code_and_requested_mode() {
    let _serial = TEST_LOCK.lock();
    let (result, events) = create_and_open_rejections();
    assert_eq!(result, Err(VaultError::Mode));
    let rejected = named(&events, "vault.open_rejected");
    assert_eq!(rejected[1]["reason"], "mode");
    assert_eq!(rejected[1]["error_code"], "VAULT_MODE");
    assert_eq!(rejected[1]["mode"], "viewer");
}
