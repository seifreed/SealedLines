//! El mensaje de un evento es texto fijo. La capa redacta los campos, pero el
//! mensaje llega tal cual (solo sin caracteres peligrosos y cortado): si se
//! compusiera con datos, esos datos saldrían en el registro. Esta prueba lee
//! el código de producción del espacio de trabajo y no deja que ocurra.
//!
//! Lee el código por sus piezas (nombres, textos y signos), no por líneas:
//! un comentario o un texto que parezcan una llamada no lo son, y una
//! llamada lo es la escriba como la escriba quien la hace.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Los ayudantes devuelven el fallo; la prueba decide detenerse con él.
type Checked<T> = Result<T, Box<dyn std::error::Error>>;

/// Macros de `tracing` que emiten un evento o abren una operación.
const MACROS: [&str; 12] = [
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "event",
    "span",
    "trace_span",
    "debug_span",
    "info_span",
    "warn_span",
    "error_span",
];

/// Nombre del campo que `tracing` toma por el mensaje.
const MESSAGE: &str = "message";

/// El único archivo que da el mensaje como campo: lo elige entre cuatro
/// textos fijos (`fn message(..) -> &'static str`), según qué se rechazó.
const MESSAGE_AS_FIELD: &str = "crates/protocol/src/viewer/origin.rs";

/// Carpetas de código de producción que registran: cada una debe aportar al
/// menos una llamada, o el recorrido ha dejado de encontrar su código.
const EMITTERS: [&str; 6] = [
    "crates/app/src",
    "crates/desktop/src",
    "crates/diagnostics/src",
    "crates/protocol/src",
    "crates/store/src",
    "src-tauri/src",
];

/// Carpetas de código de producción que no registran nada. Si una empieza a
/// hacerlo, pasa a la lista de arriba: así ninguna queda sin mirar.
const SILENT: [&str; 4] = [
    "crates/ios/src",
    "crates/mobile/src",
    "crates/qr/src",
    "crates/verifier/src",
];

/// Pieza del código que le importa al lector.
#[derive(Debug, PartialEq, Eq)]
enum Piece {
    /// Nombre: de una macro, de un campo o de lo que sea.
    Name(String),
    /// Contenido de un literal de texto, tal como está escrito.
    Text(String),
    /// Cualquier otro signo.
    Sign(char),
}

/// Lo que queda de `all` a partir de `at`; nada, si no llega tan lejos.
fn after<T>(all: &[T], at: usize) -> &[T] {
    all.get(at..).unwrap_or_default()
}

/// Las piezas de un archivo, cada una con su línea.
type Pieces = Vec<(usize, Piece)>;

/// Las piezas de un archivo, cada una con su línea. Los comentarios y los
/// literales de carácter no dejan ninguna.
fn pieces(source: &str) -> Pieces {
    let chars: Vec<char> = source.chars().collect();
    let mut found = Vec::new();
    let (mut at, mut line) = (0, 1);
    while let Some(&c) = chars.get(at) {
        let rest = after(&chars, at);
        let taken = if c == '\n' {
            line += 1;
            1
        } else if rest.starts_with(&['/', '/']) {
            rest.iter().take_while(|c| **c != '\n').count()
        } else if rest.starts_with(&['/', '*']) {
            block_comment(rest)
        } else if let Some((length, text)) = text_literal(rest) {
            found.push((line, Piece::Text(text)));
            length
        } else if c == '\'' {
            char_literal(rest)
        } else if c.is_alphabetic() || c == '_' {
            let name: String = rest
                .iter()
                .take_while(|c| c.is_alphanumeric() || **c == '_')
                .collect();
            let length = name.chars().count();
            found.push((line, Piece::Name(name)));
            length
        } else {
            if !c.is_whitespace() {
                found.push((line, Piece::Sign(c)));
            }
            1
        };
        line += rest
            .iter()
            .take(taken)
            .skip(1)
            .filter(|c| **c == '\n')
            .count();
        at += taken;
    }
    found
}

/// Caracteres que ocupa un comentario de bloque, con los que lleve dentro.
fn block_comment(rest: &[char]) -> usize {
    let (mut depth, mut at) = (0_usize, 0);
    while at < rest.len() {
        if after(rest, at).starts_with(&['/', '*']) {
            depth += 1;
            at += 2;
        } else if after(rest, at).starts_with(&['*', '/']) {
            depth -= 1;
            at += 2;
            if depth == 0 {
                break;
            }
        } else {
            at += 1;
        }
    }
    at
}

/// Un literal de texto al principio de `rest`, corriente o crudo, con o sin
/// `b` delante: los caracteres que ocupa y su contenido.
fn text_literal(rest: &[char]) -> Option<(usize, String)> {
    let prefix = usize::from(rest.first() == Some(&'b'));
    let raw = rest.get(prefix) == Some(&'r');
    let hashes = if raw {
        after(rest, prefix + 1)
            .iter()
            .take_while(|c| **c == '#')
            .count()
    } else {
        0
    };
    let open = prefix + usize::from(raw) + hashes;
    if rest.get(open) != Some(&'"') {
        return None;
    }
    let mut at = open + 1;
    let mut text = String::new();
    while let Some(&c) = rest.get(at) {
        let closes = c == '"'
            && after(rest, at + 1)
                .iter()
                .take(hashes)
                .filter(|c| **c == '#')
                .count()
                == hashes;
        if closes {
            return Some((at + 1 + hashes, text));
        }
        // En un texto corriente la barra protege al carácter que la sigue.
        if c == '\\' && !raw {
            text.push(c);
            at += 1;
        }
        text.extend(rest.get(at));
        at += 1;
    }
    Some((rest.len(), text))
}

/// Caracteres que ocupa un literal de carácter; si es la comilla de un
/// tiempo de vida (`'a`), solo ella.
fn char_literal(rest: &[char]) -> usize {
    match rest {
        ['\'', '\\', ..] => {
            let closing = rest.iter().skip(2).position(|c| *c == '\'');
            closing.map_or(1, |closing| closing + 3)
        }
        ['\'', _, '\'', ..] => 3,
        _ => 1,
    }
}

/// Signo que cierra el que abre los argumentos de una macro.
fn closing(open: char) -> Option<char> {
    match open {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        _ => None,
    }
}

/// Las piezas que hay entre el signo que abre en `open` y el que lo cierra.
fn enclosed(pieces: &[(usize, Piece)], open: usize) -> &[(usize, Piece)] {
    let mut depth = 0_usize;
    let inside = after(pieces, open + 1);
    for (offset, (_, piece)) in after(pieces, open).iter().enumerate() {
        match piece {
            Piece::Sign('(' | '[' | '{') => depth += 1,
            Piece::Sign(')' | ']' | '}') => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            return inside.get(..offset.saturating_sub(1)).unwrap_or_default();
        }
    }
    inside
}

/// Cada llamada a una macro de `names`: su línea y sus argumentos.
fn calls<'a>(
    pieces: &'a [(usize, Piece)],
    names: &BTreeSet<String>,
) -> Vec<(usize, &'a [(usize, Piece)])> {
    let mut found = Vec::new();
    for (at, window) in pieces.windows(3).enumerate() {
        if let [
            (line, Piece::Name(name)),
            (_, Piece::Sign('!')),
            (_, Piece::Sign(open)),
        ] = window
            && names.contains(name)
            && closing(*open).is_some()
        {
            found.push((*line, enclosed(pieces, at + 2)));
        }
    }
    found
}

/// Macros propias que envuelven a una de registro: lo que reciben puede
/// acabar en un mensaje, así que sus llamadas se miran igual. Se buscan
/// hasta que no sale ninguna nueva, por si una envuelve a otra.
fn wrappers(sources: &[&[(usize, Piece)]], known: &BTreeSet<String>) -> BTreeSet<String> {
    let mut names = known.clone();
    loop {
        let before = names.len();
        for pieces in sources {
            for (at, window) in pieces.windows(4).enumerate() {
                if let [
                    (_, Piece::Name(keyword)),
                    (_, Piece::Sign('!')),
                    (_, Piece::Name(name)),
                    (_, Piece::Sign(open)),
                ] = window
                    && keyword == "macro_rules"
                    && closing(*open).is_some()
                    && !calls(enclosed(pieces, at + 3), &names).is_empty()
                {
                    names.insert(name.clone());
                }
            }
        }
        if names.len() == before {
            return names;
        }
    }
}

/// Los argumentos de una llamada, separados por las comas de su nivel.
fn arguments(pieces: &[(usize, Piece)]) -> Vec<Vec<&Piece>> {
    let mut depth = 0_usize;
    let mut found = vec![Vec::new()];
    for (_, piece) in pieces {
        match piece {
            Piece::Sign('(' | '[' | '{') => depth += 1,
            Piece::Sign(')' | ']' | '}') => depth = depth.saturating_sub(1),
            _ => {}
        }
        match (piece, found.last_mut()) {
            (Piece::Sign(','), _) if depth == 0 => found.push(Vec::new()),
            (piece, Some(argument)) => argument.push(piece),
            (_, None) => {}
        }
    }
    found
}

/// El argumento da valor al campo `message`: `message = x`, `message`,
/// `%message`, `?message` o `"message" = x`.
fn names_the_message(argument: &[&Piece]) -> bool {
    let argument = match argument {
        [Piece::Sign('%' | '?'), rest @ ..] => rest,
        whole => whole,
    };
    let named = match argument.first() {
        Some(Piece::Name(name)) => name == MESSAGE,
        Some(Piece::Text(text)) => text == MESSAGE,
        _ => false,
    };
    let compared = matches!(argument, [_, Piece::Sign('='), Piece::Sign('='), ..]);
    named && !compared && matches!(argument.get(1), None | Some(Piece::Sign('=')))
}

/// Por qué una llamada no vale, o `None` si su mensaje es texto fijo.
fn defect(file: &str, call: &[(usize, Piece)]) -> Option<&'static str> {
    let holed = call.iter().any(|(_, piece)| match piece {
        // Dos llaves seguidas son una llave escrita, no un hueco.
        Piece::Text(text) => text.replace("{{", "").replace("}}", "").contains('{'),
        Piece::Name(_) | Piece::Sign(_) => false,
    });
    if holed {
        return Some("mensaje compuesto con datos");
    }
    let message_field = arguments(call)
        .iter()
        .any(|argument| names_the_message(argument));
    (message_field && file != MESSAGE_AS_FIELD).then_some("mensaje dado como campo")
}

fn is_test_code(path: &Path) -> bool {
    path.components().any(|part| {
        let part = part.as_os_str().to_string_lossy();
        part == "tests" || part == "tests.rs" || part == "testing.rs" || part == "test_support"
    })
}

fn rust_files(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") && !is_test_code(&path) {
            found.push(path);
        }
    }
}

/// Código de producción de una carpeta: cada archivo con sus piezas.
fn production(root: &Path, directory: &str) -> Checked<Vec<(String, Pieces)>> {
    let mut files = Vec::new();
    rust_files(&root.join(directory), &mut files);
    files.sort();
    let mut read = Vec::new();
    for path in files {
        let file = path
            .strip_prefix(root)?
            .to_string_lossy()
            .replace('\\', "/");
        read.push((file, pieces(&fs::read_to_string(&path)?)));
    }
    Ok(read)
}

/// Las macros de registro de `tracing`.
fn log_macros() -> BTreeSet<String> {
    MACROS.iter().map(|name| (*name).to_owned()).collect()
}

/// Carpetas `src` de los crates del espacio de trabajo y la del ejecutable.
fn source_directories(root: &Path) -> Checked<BTreeSet<String>> {
    let mut found = BTreeSet::from(["src-tauri/src".to_owned()]);
    for entry in fs::read_dir(root.join("crates"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if root.join("crates").join(&name).join("src").is_dir() {
            found.insert(format!("crates/{name}/src"));
        }
    }
    Ok(found)
}

#[test]
fn no_log_message_in_production_is_built_from_data() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().unwrap();
    // Toda carpeta de código está en una de las dos listas, y al revés: una
    // nueva no pasa sin que alguien diga si registra, y una que desaparece
    // o cambia de sitio no deja la prueba pasando en vacío.
    let listed: BTreeSet<String> = EMITTERS
        .iter()
        .chain(&SILENT)
        .map(|d| (*d).to_owned())
        .collect();
    assert_eq!(source_directories(&root).unwrap(), listed);
    let mut read = Vec::new();
    for directory in &listed {
        read.push((directory, production(&root, directory).unwrap()));
    }
    let sources: Vec<_> = read
        .iter()
        .flat_map(|(_, files)| files.iter().map(|(_, pieces)| pieces.as_slice()))
        .collect();
    let names = wrappers(&sources, &log_macros());
    // La macro que envuelve a la de las operaciones existe: si el lector
    // dejara de verla, tampoco vería sus llamadas.
    assert!(names.contains("operation_span"), "{names:?}");
    let mut defects = Vec::new();
    for (directory, files) in &read {
        let mut seen = 0;
        for (file, pieces) in files {
            for (line, call) in calls(pieces, &names) {
                seen += 1;
                if let Some(why) = defect(file, call) {
                    defects.push(format!("{file}:{line}: {why}"));
                }
            }
        }
        let emits = EMITTERS.contains(&directory.as_str());
        assert_eq!(seen > 0, emits, "{directory}: {seen} llamadas leídas");
    }
    assert!(defects.is_empty(), "{defects:#?}");
}

/// Lo que el lector dice de cada llamada de `source`, en orden: su línea y
/// su defecto, si lo tiene.
fn read(file: &str, source: &str) -> Vec<(usize, Option<&'static str>)> {
    let pieces = pieces(source);
    let names = wrappers(&[pieces.as_slice()], &log_macros());
    calls(&pieces, &names)
        .into_iter()
        .map(|(line, call)| (line, defect(file, call)))
        .collect()
}

const COMPOSED: Option<&str> = Some("mensaje compuesto con datos");
const AS_FIELD: Option<&str> = Some("mensaje dado como campo");

/// El lector distingue lo que debe: un mensaje con un hueco, uno dado como
/// campo y uno fijo, también con un paréntesis dentro del texto.
#[test]
fn reader_tells_a_fixed_message_from_a_composed_one() {
    let source = r#"
        tracing::info!(event_name = "a.b", count = lines.len(), "Texto (fijo)");
        tracing::warn!(target: T, event_name = "a.c", "Falló {reason}");
        tracing::warn!(event_name = "a.d", "Falló: {}", error);
        tracing::debug!(event_name = "a.e", message = text);
        other_info!("no es {}", una_macro_de_registro);
    "#;
    assert_eq!(
        read("crates/x/src/y.rs", source),
        [(2, None), (3, COMPOSED), (4, COMPOSED), (5, AS_FIELD)]
    );
    let allowed = read(MESSAGE_AS_FIELD, source);
    assert_eq!(
        allowed,
        [(2, None), (3, COMPOSED), (4, COMPOSED), (5, None)],
        "en su archivo, el mensaje como campo se admite"
    );
}

/// Las formas que un lector por líneas y comillas dejaba pasar: una comilla
/// protegida antes del hueco, un texto crudo, el campo sin espacios o
/// abreviado, `span!` y `event!`, y los otros dos signos de apertura.
#[test]
fn reader_sees_a_composed_message_however_the_call_is_written() {
    let source = r##"
        tracing::info!(event_name = "a.a", "Dijo \"algo\" {dato}");
        tracing::info!(event_name = "a.b", r#"Crudo "{dato}""#);
        tracing::info!(event_name = "a.c", message=texto);
        tracing::info!(event_name = "a.d", message);
        tracing::info!(event_name = "a.e", %message);
        tracing::info!(event_name = "a.f", "message" = texto);
        tracing::span!(Level::INFO, "operation", "Abre {dato}");
        tracing::event!(Level::WARN, event_name = "a.g", "Pasa {}", dato);
        tracing::warn! {event_name = "a.h", "Llaves {dato}"};
        tracing::warn![event_name = "a.i", "Corchetes {dato}"];
        tracing::warn!
            (event_name = "a.j", "En otra línea {dato}");
    "##;
    let found = read("crates/x/src/y.rs", source);
    let expected = [
        COMPOSED, COMPOSED, AS_FIELD, AS_FIELD, AS_FIELD, AS_FIELD, COMPOSED, COMPOSED, COMPOSED,
        COMPOSED, COMPOSED,
    ];
    let lines: Vec<_> = (2..).zip(expected).collect();
    assert_eq!(found, lines);
}

/// Y lo que no es una llamada o no es un hueco no se toma por ello: un
/// comentario, un texto que parece una llamada, una llave escrita dos veces,
/// un campo que solo empieza como `message`, una comparación y un carácter
/// que es una comilla.
#[test]
fn reader_does_not_take_for_a_defect_what_is_not_one() {
    let source = r#"
        // tracing::info!(event_name = "a.a", "Comentado {dato}");
        /* tracing::info!(event_name = "a.b", "En bloque {dato}"); /* dentro */ sigue */
        let texto = "tracing::info!(\"En un texto {dato}\")";
        tracing::info!(event_name = "a.c", "Llaves escritas {{así}}");
        tracing::info!(event_name = "a.d", message_count = cuenta, "Fijo");
        tracing::info!(event_name = "a.e", same = message == other, "Fijo");
        let comilla = '"'; tracing::info!(event_name = "a.f", "Fijo");
        fn prestado<'a>(texto: &'a str) { tracing::info!(event_name = "a.g", "Fijo"); }
    "#;
    assert_eq!(
        read("crates/x/src/y.rs", source),
        [(5, None), (6, None), (7, None), (8, None), (9, None)]
    );
}

/// Una macro propia que envuelve a una de registro pasa lo que recibe: sus
/// llamadas se miran como las de la macro que envuelve, también si la
/// envuelve otra.
#[test]
fn reader_follows_the_macros_that_wrap_a_log_macro() {
    let source = r#"
        macro_rules! anotado {
            ($($campos:tt)*) => { tracing::info!(target: T, $($campos)*) };
        }
        macro_rules! avisado {
            ($texto:literal, $dato:expr) => { anotado!(event_name = "a.a", $texto, $dato) };
        }
        macro_rules! ajena {
            ($texto:literal) => { format!($texto) };
        }
        anotado!(event_name = "a.b", "Fijo");
        anotado!(event_name = "a.c", "Compuesto {dato}");
        avisado!("Compuesto {}", dato);
        ajena!("No registra {dato}");
    "#;
    let found = read("crates/x/src/y.rs", source);
    // Las dos llamadas de dentro de las macros y las tres de fuera.
    assert_eq!(
        found,
        [
            (3, None),
            (6, None),
            (11, None),
            (12, COMPOSED),
            (13, COMPOSED)
        ]
    );
}
