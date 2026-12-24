//! Errores que la interfaz notifica: una lista cerrada de tipos, sin texto libre.
use super::super::*;
use sealedlines_diagnostics::testing::{capture, named};
use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error, MapDeserializer};

const SENTINEL: &str = "texto de una conversación";

fn kind_from(text: &str) -> Result<UiErrorKind, Error> {
    UiErrorKind::deserialize(text.into_deserializer())
}

#[test]
fn ui_error_kind_reads_the_four_listed_kinds() {
    assert_eq!(kind_from("render").unwrap(), UiErrorKind::Render);
    assert_eq!(
        kind_from("unhandled_error").unwrap(),
        UiErrorKind::UnhandledError
    );
    assert_eq!(
        kind_from("unhandled_rejection").unwrap(),
        UiErrorKind::UnhandledRejection
    );
    assert_eq!(kind_from("ipc_rejected").unwrap(), UiErrorKind::IpcRejected);
}

#[test]
fn ui_error_kind_rejects_what_is_not_listed() {
    for rejected in ["Render", "otro", "", SENTINEL, "render "] {
        assert!(kind_from(rejected).is_err(), "{rejected:?}");
    }
}

#[test]
fn ui_error_kind_rejects_a_kind_with_free_text() {
    let with_text = MapDeserializer::<_, Error>::new([("render", SENTINEL)].into_iter());
    assert!(UiErrorKind::deserialize(with_text).is_err());
}

#[test]
fn ui_error_kind_rejects_extra_fields() {
    let with_fields =
        MapDeserializer::<_, Error>::new([("kind", "render"), ("message", SENTINEL)].into_iter());
    assert!(UiErrorKind::deserialize(with_fields).is_err());
}

#[test]
fn ui_error_logs_only_the_kind() {
    let ((), events) = capture(|| {
        log_ui_error(UiErrorKind::Render);
        log_ui_error(UiErrorKind::UnhandledError);
        log_ui_error(UiErrorKind::UnhandledRejection);
        log_ui_error(UiErrorKind::IpcRejected);
    });
    let reported = named(&events, "ui.error");
    let seen: Vec<_> = reported
        .iter()
        .map(|event| {
            (
                event["kind"].as_str().unwrap(),
                event["level"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("render", "ERROR"),
            ("unhandled_error", "ERROR"),
            ("unhandled_rejection", "ERROR"),
            ("ipc_rejected", "WARN"),
        ]
    );
    assert_eq!(events.len(), 4);
}
