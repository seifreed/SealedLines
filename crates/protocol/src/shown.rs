//! Texto tal como puede enseñarse: los caracteres de una lista cerrada, que no
//! se ven o que cambian el orden de lectura, van señalados, para que quien
//! pinta escriba su código y nunca el carácter. Es la única definición del
//! conjunto; la comparten el aviso del importador, la revisión, las líneas
//! reveladas del escritorio y el informe del móvil, y coincide con
//! `verify/display.mjs` y con `Segment.java` (`contracts/shown-text.json` lo
//! comprueba en todos, punto a punto).

/// Carácter de la lista cerrada de `contracts/shown-text.json` (decisiones
/// 0035 y 0038):
///
/// - controles, salvo el salto de línea y el tabulador, que componen el texto;
/// - los separadores de línea y de párrafo y la anotación interlineal;
/// - todo punto que Unicode manda no pintar (`Default_Ignorable_Code_Point`):
///   guion opcional, unión de grafemas, marca árabe, rellenos de hangul,
///   vocales jemeres inherentes, selectores y separador mongoles, espacios de
///   ancho cero, marcas, inversiones y aislantes de dirección, operadores
///   invisibles, controles en desuso, selectores de variación, marca de orden
///   de bytes, controles de taquigrafía y de notación musical y el bloque
///   entero de etiquetas, con sus reservados.
///
/// Quedan fuera a sabiendas U+FE0E y U+FE0F, que eligen la presentación de
/// texto o de emoji del carácter anterior. La lista va escrita punto a punto y
/// no se toma de las tablas de Unicode de cada entorno, para que los cuatro
/// verificadores no difieran según la versión que traigan. La regla no mira el
/// contexto: la unión de ancho cero de un emoji compuesto y las etiquetas de
/// una bandera de subdivisión también se señalan.
pub(crate) fn is_marked(character: char) -> bool {
    match character {
        '\n' | '\t' => false,
        '\u{00ad}'
        | '\u{034f}'
        | '\u{061c}'
        | '\u{115f}'..='\u{1160}'
        | '\u{17b4}'..='\u{17b5}'
        | '\u{180b}'..='\u{180f}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{3164}'
        | '\u{fe00}'..='\u{fe0d}'
        | '\u{feff}'
        | '\u{ffa0}'
        | '\u{fff0}'..='\u{fffb}'
        | '\u{1bca0}'..='\u{1bca3}'
        | '\u{1d173}'..='\u{1d17a}'
        | '\u{e0000}'..='\u{e0fff}' => true,
        other => other.is_control(),
    }
}

/// Trozo de un texto en el que los caracteres invisibles están señalados.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fragment {
    /// Texto que se ve tal cual.
    Visible(String),
    /// Un carácter señalado, que quien lo enseñe debe nombrar.
    Invisible(char),
}

/// Código con el que se nombra un carácter señalado, como `U+202E`.
pub fn code(character: char) -> String {
    format!("U+{:04X}", u32::from(character))
}

/// Parte `text` en trozos que se ven y caracteres señalados, en orden. Unidos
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
    use super::{Fragment, Segment, code, fragments, is_marked};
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
    struct Unmarked {
        codes: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Shared {
        marked: Vec<String>,
        unmarked: Unmarked,
        cases: Vec<Case>,
    }

    /// Extremos de un rango `U+0000-U+0008` o de un solo código `U+061C`.
    fn range(written: &str) -> Option<(u32, u32)> {
        let mut ends = written
            .split('-')
            .map(|end| u32::from_str_radix(end.strip_prefix("U+")?, 16).ok());
        let first = ends.next()??;
        let last = match ends.next() {
            Some(last) => last?,
            None => first,
        };
        ends.next().is_none().then_some((first, last))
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
    fn shown_marked_set_is_exactly_the_one_of_the_shared_contract() -> Result<(), serde_json::Error>
    {
        let shared = shared()?;
        let ranges: Vec<(u32, u32)> = shared
            .marked
            .iter()
            .filter_map(|written| range(written))
            .collect();
        assert_eq!(ranges.len(), shared.marked.len());
        let differing: Vec<String> = (0..=u32::from(char::MAX))
            .filter_map(char::from_u32)
            .filter(|&character| {
                let point = u32::from(character);
                let listed = ranges
                    .iter()
                    .any(|&(first, last)| (first..=last).contains(&point));
                listed != is_marked(character)
            })
            .map(code)
            .collect();
        assert_eq!(differing, Vec::<String>::new());
        Ok(())
    }

    /// Lo que se deja pasar a sabiendas está escrito en el contrato y de
    /// verdad no se señala.
    #[test]
    fn shown_presentation_selectors_are_left_unmarked_on_purpose() -> Result<(), serde_json::Error>
    {
        let unmarked = shared()?.unmarked.codes;
        assert_eq!(unmarked, ["U+FE0E", "U+FE0F"]);
        for character in ['\u{fe0e}', '\u{fe0f}'] {
            assert!(!is_marked(character), "{}", code(character));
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
