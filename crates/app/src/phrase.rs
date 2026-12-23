//! Política de frases de los almacenes: la aplican los casos de uso y el
//! adaptador al abrir, y la presentación la enseña tal cual.
use super::error::VaultError;
use std::fmt;

/// Longitud mínima de una frase, en caracteres.
pub const PHRASE_MIN_CHARS: usize = 15;
/// Tamaño máximo de una frase, en bytes.
pub const PHRASE_MAX_BYTES: usize = 512;

/// La frase cumple la política de longitud.
pub fn validate_phrase(phrase: &str) -> Result<(), VaultError> {
    if phrase.chars().count() < PHRASE_MIN_CHARS || phrase.len() > PHRASE_MAX_BYTES {
        return Err(VaultError::Phrase);
    }
    Ok(())
}

/// Texto que recuerda la política, con los límites escritos una sola vez.
pub(crate) fn write_policy(f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(
        f,
        "Revisa la frase y su confirmación ({PHRASE_MIN_CHARS} caracteres a {PHRASE_MAX_BYTES} bytes)"
    )
}
