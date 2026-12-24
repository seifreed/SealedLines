//! Texto tal como puede enseñarse: los caracteres que no se ven o que cambian
//! el orden de lectura van señalados, para que quien pinta escriba su código y
//! nunca el carácter. Es la única definición del conjunto; la comparten el
//! aviso del importador, la revisión, las líneas reveladas del escritorio y el
//! informe del móvil, y coincide con `verify/display.mjs`
//! (`contracts/shown-text.json` lo comprueba en todos).

/// Carácter que no se ve, que mueve el cursor o que cambia el sentido de la
/// lectura: controles (salvo el salto de línea y el tabulador, que componen
/// el texto), la marca árabe, espacios de ancho cero, marcas, inversiones y
/// aislantes de dirección, separadores de línea Unicode, operadores
/// invisibles y la marca de orden de bytes.
pub(crate) fn is_marked(character: char) -> bool {
    match character {
        '\n' | '\t' => false,
        '\u{061c}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{2069}'
        | '\u{feff}' => true,
        other => other.is_control(),
    }
}

/// Trozo de un texto en el que los caracteres invisibles están señalados.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fragment {
    /// Texto que se ve tal cual.
    Visible(String),
    /// Un carácter invisible, que quien lo enseñe debe nombrar.
    Invisible(char),
}

/// Código con el que se nombra un carácter señalado, como `U+202E`.
pub fn code(character: char) -> String {
    format!("U+{:04X}", u32::from(character))
}

/// Parte `text` en trozos que se ven y caracteres invisibles, en orden. Unidos
/// de nuevo dan el texto original.
pub fn fragments(text: &str) -> Vec<Fragment> {
    let mut parts = Vec::new();
    let mut visible = String::new();
    for character in text.chars() {
        if is_marked(character) {
            if !visible.is_empty() {
                parts.push(Fragment::Visible(std::mem::take(&mut visible)));
            }
            parts.push(Fragment::Invisible(character));
        } else {
            visible.push(character);
        }
    }
    if !visible.is_empty() {
        parts.push(Fragment::Visible(visible));
    }
    parts
}

/// Trozo de un texto tal como cruza a una interfaz: lo que se ve tal cual o
/// el código de un carácter señalado, nunca el carácter. Es la forma que
/// escriben el escritorio y el móvil y la de `contracts/shown-text.json`:
/// una sola definición para que no puedan divergir.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Segment {
    /// Texto que se ve tal cual.
    Text(String),
    /// Código Unicode del carácter señalado, como `U+202E`.
    Code(String),
}
impl Segment {
    /// `text` partido en trozos, en orden.
    pub fn split(text: &str) -> Vec<Self> {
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

#[cfg(test)]
mod tests {
    use super::{Fragment, Segment, fragments};
    use serde::Deserialize;

    /// Casos que comparten todos los verificadores.
    const SHARED: &str = include_str!("../../../contracts/shown-text.json");

    #[derive(Deserialize)]
    struct Case {
        name: String,
        text: String,
        segments: Vec<Segment>,
    }
    #[derive(Deserialize)]
    struct Shared {
        cases: Vec<Case>,
    }

    fn shared() -> Result<Shared, serde_json::Error> {
        serde_json::from_str(SHARED)
    }

    #[test]
    fn shown_shared_cases_are_split_as_every_verifier_shows_them() -> Result<(), serde_json::Error>
    {
        for case in shared()?.cases {
            let shown = Segment::split(&case.text);
            assert_eq!(shown, case.segments, "{}", case.name);
        }
        Ok(())
    }

    #[test]
    fn shown_fragments_joined_again_are_the_original_text() -> Result<(), serde_json::Error> {
        for case in shared()?.cases {
            let joined: String = fragments(&case.text)
                .into_iter()
                .map(|fragment| match fragment {
                    Fragment::Visible(text) => text,
                    Fragment::Invisible(character) => character.to_string(),
                })
                .collect();
            assert_eq!(joined, case.text, "{}", case.name);
        }
        Ok(())
    }
}
