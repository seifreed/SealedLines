//! Registro de las lecturas de archivos: la que se admite y cada rechazo con su motivo.
use super::*;

/// Cuatro lecturas rechazadas, en este orden: un directorio, un archivo por
/// encima del límite, un archivo ausente y una extensión no admitida.
/// Devuelve los eventos que dejaron.
fn rejected_reads() -> Vec<Value> {
    let directory = directory();
    let path = ios_export(directory.path());
    let ((), events) = capture(|| {
        assert!(read_exchange(directory.path()).is_err());
        assert!(read_bounded(&path, 3).is_err());
        assert!(read_exchange(&directory.path().join("ausente.slines")).is_err());
        assert!(read_transcript(&directory.path().join("conversation.zip")).is_err());
    });
    events
}

#[test]
fn log_transcript_read_is_one_debug_event_with_the_file_size() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let path = ios_export(directory.path());
    let ((), events) = capture(|| {
        read_transcript(&path).unwrap();
    });
    let read: Vec<_> = named(&events, "file.read");
    assert_eq!(read.len(), 1);
    assert_eq!(read[0]["level"], "DEBUG");
    assert_eq!(read[0]["bytes"], std::fs::metadata(&path).unwrap().len());
}

#[test]
fn log_rejected_reads_are_one_warning_each_and_nothing_else() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let events = rejected_reads();
    assert_clean(&events);
    let rejected = named(&events, "file.read_rejected");
    assert_eq!(rejected.len(), 4);
    assert_eq!(events.len(), 4);
    assert!(rejected.iter().all(|e| e["level"] == "WARN"));
}

#[test]
fn log_rejected_directory_read_carries_reason_limit_and_code() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let events = rejected_reads();
    let rejected = named(&events, "file.read_rejected");
    // Windows no deja abrir un directorio: el rechazo llega un paso antes.
    let directory_reason = if cfg!(windows) { "open" } else { "not_regular" };
    assert_eq!(rejected[0]["reason"], directory_reason);
    assert_eq!(rejected[0]["limit"], sealedlines_protocol::DELIVERY_LIMIT);
    assert_eq!(rejected[0]["error_code"], "APP_INPUT");
}

#[test]
fn log_rejected_read_over_the_limit_carries_the_limit_and_its_code() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let events = rejected_reads();
    let rejected = named(&events, "file.read_rejected");
    assert_eq!(rejected[1]["reason"], "limit");
    assert_eq!(rejected[1]["limit"], 3);
    assert_eq!(rejected[1]["error_code"], "PROTO_LIMIT");
}

#[test]
fn log_rejected_read_of_a_missing_file_carries_the_system_error_kind() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let events = rejected_reads();
    let rejected = named(&events, "file.read_rejected");
    assert_eq!(rejected[2]["reason"], "open");
    assert_eq!(rejected[2]["error_type"], "NotFound");
}

#[test]
fn log_rejected_read_by_extension_names_that_reason() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let events = rejected_reads();
    let rejected = named(&events, "file.read_rejected");
    assert_eq!(rejected[3]["reason"], "extension");
}
