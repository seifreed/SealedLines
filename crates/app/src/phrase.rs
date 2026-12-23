//! Política de frases de los almacenes. La comprueba el adaptador al crear,
//! abrir o configurar la coacción, y la presentación la enseña tal cual.
use super::error::VaultError;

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
