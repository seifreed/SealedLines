use serde_json::Value;

/// Únicos campos que pueden salir en un evento. Cualquier otro se sustituye
/// por `[redacted]`: añadir un campo aquí es una decisión de privacidad.
pub const SAFE_FIELDS: &[&str] = &[
    "approve",
    "attempt",
    "bytes",
    "command",
    "confirmed",
    "correlation_id",
    "count",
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
    "screen",
    "stage",
    "state",
    "step",
    "suppressed",
    "version",
    "warnings",
];

pub const REDACTED: &str = "[redacted]";
const MAX_TOKEN: usize = 40;
const MAX_MESSAGE: usize = 200;

fn is_unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Texto de una sola línea: sin caracteres de control ni de reordenación y con
/// longitud acotada. Impide inyectar líneas o secuencias de terminal.
pub fn sanitize_text(text: &str) -> String {
    text.chars()
        .take(MAX_MESSAGE)
        .map(|c| if is_unsafe_char(c) { '\u{FFFD}' } else { c })
        .collect()
}

/// Los valores de texto solo pasan si son identificadores cortos: códigos,
/// nombres de operación o un identificador de correlación.
fn is_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_TOKEN
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
}

/// Forma de UUID o de 32 dígitos hexadecimales: lo que tienen los
/// identificadores de peticiones y expedientes. Solo `correlation_id` puede
/// llevarla, porque se genera al azar para cada operación.
fn looks_like_identifier(value: &str) -> bool {
    let hex = |text: &str| text.bytes().all(|b| b.is_ascii_hexdigit());
    match value.len() {
        32 => hex(value),
        36 => value.split('-').map(str::len).eq([8, 4, 4, 4, 12]) && hex(&value.replace('-', "")),
        _ => false,
    }
}

pub(crate) fn safe_value(field: &str, value: Value) -> Value {
    if !SAFE_FIELDS.contains(&field) {
        return Value::String(REDACTED.into());
    }
    match value {
        Value::String(text)
            if !is_token(&text) || (field != "correlation_id" && looks_like_identifier(&text)) =>
        {
            Value::String(REDACTED.into())
        }
        other => other,
    }
}
