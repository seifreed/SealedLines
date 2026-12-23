//! Política de frases de los almacenes. La aplican los casos de uso al
//! construir una `Phrase`, que es lo único que acepta la puerta de los
//! almacenes; la presentación enseña los límites tal cual.
use super::error::VaultError;
use std::fmt;
use zeroize::Zeroizing;

/// Longitud mínima de una frase, en caracteres.
pub const PHRASE_MIN_CHARS: usize = 15;
/// Tamaño máximo de una frase, en bytes.
pub const PHRASE_MAX_BYTES: usize = 512;

/// Frase de un almacén que cumple la política de longitud. No hay otra
/// forma de construirla, así que un adaptador nunca recibe una frase vacía
/// ni una que la política rechaza. Se borra de la memoria al soltarla.
pub struct Phrase(Zeroizing<String>);

impl Phrase {
    /// Comprueba la política y, si se cumple, entrega la frase.
    pub fn new(text: Zeroizing<String>) -> Result<Self, VaultError> {
        if text.chars().count() < PHRASE_MIN_CHARS || text.len() > PHRASE_MAX_BYTES {
            return Err(VaultError::Phrase);
        }
        Ok(Self(text))
    }
    /// El texto de la frase.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Texto que recuerda la política, con los límites escritos una sola vez.
pub(crate) fn write_policy(f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(
        f,
        "Revisa la frase y su confirmación ({PHRASE_MIN_CHARS} caracteres a {PHRASE_MAX_BYTES} bytes)"
    )
}
