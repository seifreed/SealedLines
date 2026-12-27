//! Pruebas del importador. Aquí queda lo que comparten; cada tema tiene su archivo.
use super::*;
use crate::{
    Decision, SourceCase, ViewerCase, VisibleLine,
    test_support::{SystemTimed as _, issue_v1},
    verify_initial,
};
/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
const ANDROID: &[u8] = include_bytes!("../../../../examples/whatsapp/android.txt");
const IOS: &[u8] = include_bytes!("../../../../examples/whatsapp/ios.txt");
fn parse(text: &str) -> ImportSession {
    ImportSession::parse(text.as_bytes()).unwrap()
}
fn lines(n: usize) -> String {
    "21/12/26, 9:15 - Iris: Texto ficticio\n".repeat(n)
}

/// Muestra sintética de `examples/` por nombre.
macro_rules! sample {
    ($dir:literal, $($name:literal),+ $(,)?) => {
        [$(($name, include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/", $dir, "/", $name)).as_slice())),+]
    };
}
fn numbers(value: &serde_json::Value) -> Vec<usize> {
    value
        .as_array()
        .map(|list| {
            list.iter()
                .map(|n| usize::try_from(n.as_u64().unwrap()).unwrap())
                .collect()
        })
        .unwrap_or_default()
}
/// Todas las confirmaciones menos la de los participantes.
const WITHOUT_PARTICIPANTS: Confirmations = Confirmations {
    participants: false,
    ..crate::test_support::ALL_CONFIRMED
};
/// Orden que indica la persona: día primero o mes primero.
fn person_order(day_first: bool) -> DateOrder {
    if day_first {
        DateOrder::DayMonth
    } else {
        DateOrder::MonthDay
    }
}
/// Comprueba una sesión ya leída contra su contrato de `esperado*.json`.
fn check_contract(name: &str, mut session: ImportSession, contract: &serde_json::Value) {
    assert_eq!(session.profile().token(), contract["profile"], "{name}");
    assert_eq!(session.records().len(), contract["records"], "{name}");
    if let Some(order) = contract.get("date_order") {
        assert_eq!(
            session.date_order().map(DateOrder::token),
            order.as_str(),
            "{name}"
        );
    }
    if let Some(day_first) = contract.get("day_first") {
        let question = &contract["date_question"];
        assert_eq!(
            session
                .date_question()
                .map(|(a, b)| (u64::from(a), u64::from(b))),
            Some((question[0].as_u64().unwrap(), question[1].as_u64().unwrap())),
            "{name}"
        );
        assert!(matches!(
            session.review_range(1, 1),
            Err(ImportError::DateOrder)
        ));
        session
            .set_date_order(person_order(day_first.as_bool().unwrap()))
            .unwrap();
    }
    let barriers: Vec<_> = session
        .records()
        .iter()
        .enumerate()
        .filter(|(_, r)| r.is_barrier())
        .map(|(i, _)| i + 1)
        .collect();
    assert_eq!(barriers, numbers(&contract["barriers"]), "{name}");
    if contract.get("edited").is_some() {
        let edited: Vec<_> = session
            .records()
            .iter()
            .enumerate()
            .filter(|(_, r)| r.warnings.contains(&Warning::Edited))
            .map(|(i, _)| i + 1)
            .collect();
        assert_eq!(edited, numbers(&contract["edited"]), "{name}");
    }
    let range = numbers(&contract["range"]);
    let review = session.review_range(range[0], range[1]).unwrap();
    let rows: Vec<_> = review
        .rows()
        .iter()
        .map(|r| serde_json::json!({"alias":r.alias,"text":r.text}))
        .collect();
    assert_eq!(serde_json::json!(rows), contract["rows"], "{name}");
    // Cada barrera impide cruzarla.
    for barrier in barriers {
        assert!(matches!(
            session.review_range(barrier, barrier),
            Err(ImportError::Barrier)
        ));
    }
}
fn telegram(messages: &str) -> Result<ImportSession, ImportError> {
    ImportSession::parse_telegram(
        format!(r#"{{"name":"Ficticio","type":"personal_chat","id":1,"messages":[{messages}]}}"#)
            .as_bytes(),
    )
}
fn message(extra: &str) -> String {
    format!(
        r#"{{"id":1,"type":"message","date":"2026-12-21T09:15:00","from":"Iris","from_id":"user1","text":"Texto ficticio"{extra}}}"#
    )
}

use sealedlines_diagnostics::testing::{capture, capture_lines, named};
use sealedlines_diagnostics::{Config, Format};

/// Comprueba que una lectura se rechaza con ese error y por esa comprobación.
///
/// El error público agrupa varias comprobaciones bajo un mismo código (seis
/// bajo `Header`, cuatro bajo `Encoding`, cinco bajo `Json`) porque la persona
/// recibe la misma indicación en todas, y el motivo no forma parte del tipo
/// para que la interfaz no dependa de cada regla. Cuál falló consta solo en
/// el campo `reason` de `import.rejected`, un nombre fijo: es lo más preciso
/// que se puede observar, y lo que distingue una regla de la de al lado.
#[track_caller]
fn assert_read_rejected<T>(
    read: impl FnOnce() -> Result<T, ImportError>,
    error: ImportError,
    reason: &str,
    case: &str,
) {
    let (result, events) = capture(|| read().map(|_| ()));
    assert_eq!(result, Err(error), "{case:?}");
    let rejected = named(&events, "import.rejected");
    assert_eq!(rejected.len(), 1, "un único rechazo: {case:?}");
    assert_eq!(rejected[0]["reason"], reason, "{case:?}");
    assert_eq!(rejected[0]["error_code"], error.code(), "{case:?}");
}
/// Un TXT de WhatsApp rechazado por su cabecera, con la comprobación que falló.
#[track_caller]
fn assert_header_rejected(text: &str, reason: &str) {
    let read = || ImportSession::parse(text.as_bytes());
    assert_read_rejected(read, ImportError::Header, reason, text);
}
/// Mensajes de un chat de Telegram rechazados, con la comprobación que falló.
#[track_caller]
fn assert_telegram_rejected(messages: &str, error: ImportError, reason: &str) {
    assert_read_rejected(|| telegram(messages), error, reason, messages);
}

mod date_order;
mod dates;
mod delivery;
mod exports;
mod headers;
mod invisible;
mod limits;
mod line_start;
mod log;
mod log_flow;
mod log_review;
mod markers;
mod ranges;
mod review;
mod telegram_json;
mod telegram_limits;
mod telegram_text;
