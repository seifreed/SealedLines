//! Texto que cruza a la interfaz ya partido: lo que se ve tal cual y el
//! código de cada carácter que no se ve o que cambia el orden de lectura. La
//! interfaz pinta los trozos; nunca recibe el carácter señalado.
use sealedlines_protocol::shown::{Fragment, code, fragments};
use serde::Serialize;

/// Trozo de un texto con los caracteres invisibles ya señalados.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Segment {
    /// Texto que se ve tal cual.
    Text(String),
    /// Código Unicode de un carácter invisible, como `U+200B`.
    Code(String),
}
impl Segment {
    /// `text` partido en trozos, en orden.
    pub(crate) fn split(text: &str) -> Vec<Self> {
        fragments(text).into_iter().map(Self::from).collect()
    }
}
impl From<Fragment> for Segment {
    fn from(fragment: Fragment) -> Self {
        match fragment {
            Fragment::Visible(text) => Self::Text(text),
            Fragment::Invisible(character) => Self::Code(code(character)),
        }
    }
}
