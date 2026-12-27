//! Campos que pueden salir en un evento. La lista está escrita aquí a mano y
//! no se toma de la del código: añadir o quitar un campo es una decisión de
//! privacidad, y debe verse en dos sitios.

use sealedlines_diagnostics::testing::{SAFE_FIELDS, capture};
use serde_json::{Map, Value};

/// Los únicos campos que salen sin redactar.
const ALLOWED: [&str; 41] = [
    "approve",
    "bytes",
    "capped_lines",
    "command",
    "confirmed",
    "correlation_id",
    "count",
    "dropped_lines",
    "duration_ms",
    "entries",
    "error_code",
    "error_type",
    "event_name",
    "file",
    "key",
    "kind",
    "limit",
    "location",
    "mode",
    "operation",
    "outcome",
    "page",
    "participants",
    "pending",
    "platform",
    "positions",
    "profile",
    "purpose",
    "reason",
    "result",
    "revision",
    "rows",
    "schema_from",
    "schema_to",
    "stage",
    "state",
    "step",
    "suppressed",
    "version",
    "warnings",
    "write_failures",
];

/// Valor que cualquier campo permitido deja pasar: un identificador corto.
const VALUE: &str = "valor";

/// Emite cada campo permitido con [`VALUE`]. Un punto de emisión admite
/// treinta y dos campos, así que van en dos eventos.
fn emit_every_allowed_field() {
    tracing::info!(
        event_name = VALUE,
        approve = VALUE,
        bytes = VALUE,
        capped_lines = VALUE,
        command = VALUE,
        confirmed = VALUE,
        correlation_id = VALUE,
        count = VALUE,
        dropped_lines = VALUE,
        duration_ms = VALUE,
        entries = VALUE,
        error_code = VALUE,
        error_type = VALUE,
        file = VALUE,
        key = VALUE,
        kind = VALUE,
        limit = VALUE,
        location = VALUE,
        mode = VALUE,
        operation = VALUE,
        outcome = VALUE,
        "Primera mitad"
    );
    tracing::info!(
        page = VALUE,
        participants = VALUE,
        pending = VALUE,
        platform = VALUE,
        positions = VALUE,
        profile = VALUE,
        purpose = VALUE,
        reason = VALUE,
        result = VALUE,
        revision = VALUE,
        rows = VALUE,
        schema_from = VALUE,
        schema_to = VALUE,
        stage = VALUE,
        state = VALUE,
        step = VALUE,
        suppressed = VALUE,
        version = VALUE,
        warnings = VALUE,
        write_failures = VALUE,
        "Segunda mitad"
    );
}

#[test]
fn every_allowed_field_reaches_the_log_as_it_was_written() {
    let ((), events) = capture(emit_every_allowed_field);
    assert_eq!(events.len(), 2, "{events:?}");
    let mut written = Map::new();
    for event in &events {
        written.extend(event.as_object().unwrap().clone());
    }
    for field in ALLOWED {
        assert_eq!(written.get(field), Some(&Value::from(VALUE)), "{field}");
    }
}

/// La lista del código es esta, campo a campo: ni uno más ni uno menos.
#[test]
fn allowed_fields_are_exactly_the_listed_ones() {
    assert_eq!(SAFE_FIELDS.len(), ALLOWED.len());
    let mut listed = SAFE_FIELDS.to_vec();
    listed.sort_unstable();
    assert_eq!(listed, ALLOWED);
}

/// Un campo que se parece a uno permitido no lo es: el plural, el singular
/// o un trozo del nombre se retiran con el mismo valor que el otro deja
/// pasar.
#[test]
fn field_that_only_resembles_an_allowed_one_is_redacted() {
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "campos.parecidos",
            approved = VALUE,
            commands = VALUE,
            entry = VALUE,
            limits = VALUE,
            pages = VALUE,
            participant = VALUE,
            position = VALUE,
            revisions = VALUE,
            row = VALUE,
            schema = VALUE,
            stages = VALUE,
            states = VALUE,
            steps = VALUE,
            versions = VALUE,
            warning = VALUE,
            "Parecidos"
        );
    });
    let event = events[0].as_object().unwrap();
    for field in [
        "approved",
        "commands",
        "entry",
        "limits",
        "pages",
        "participant",
        "position",
        "revisions",
        "row",
        "schema",
        "stages",
        "states",
        "steps",
        "versions",
        "warning",
    ] {
        assert_eq!(
            event.get(field),
            Some(&Value::from("[redacted]")),
            "{field}"
        );
    }
}
