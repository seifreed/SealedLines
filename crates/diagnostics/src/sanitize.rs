use serde_json::Value;

/// Únicos campos que pueden salir en un evento. Cualquier otro se sustituye
/// por `[redacted]`: añadir un campo aquí es una decisión de privacidad.
pub(crate) const SAFE_FIELDS: &[&str] = &[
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

pub(crate) const REDACTED: &str = "[redacted]";
/// Longitud máxima de un valor de texto admitido como identificador corto.
const MAX_TOKEN: usize = 40;
/// Caracteres del mensaje que se conservan.
const MAX_MESSAGE: usize = 200;
/// Longitud de un UUID sin guiones: 32 dígitos hexadecimales.
const HEX_ID_LEN: usize = 32;
/// Longitud de un UUID con guiones y tamaño de cada uno de sus grupos.
const UUID_LEN: usize = 36;
const UUID_GROUPS: [usize; 5] = [8, 4, 4, 4, 12];

fn is_unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Texto de una sola línea: sin caracteres de control ni de reordenación y con
/// longitud acotada. Impide inyectar líneas o secuencias de terminal.
pub(crate) fn sanitize_text(text: &str) -> String {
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
        HEX_ID_LEN => hex(value),
        UUID_LEN => value.split('-').map(str::len).eq(UUID_GROUPS) && hex(&value.replace('-', "")),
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
