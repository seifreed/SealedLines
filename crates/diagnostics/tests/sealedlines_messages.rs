//! El mensaje de un evento es texto fijo. La capa redacta los campos, pero el
//! mensaje llega tal cual (solo sin caracteres peligrosos y cortado): si se
//! compusiera con datos, esos datos saldrían en el registro. Esta prueba lee
//! el código de producción del espacio de trabajo y no deja que ocurra.

use std::fs;
use std::path::{Path, PathBuf};

/// Los ayudantes devuelven el fallo; la prueba decide detenerse con él.
type Checked<T> = Result<T, Box<dyn std::error::Error>>;

/// Macros de `tracing` que emiten un evento o abren una operación.
const MACROS: [&str; 11] = [
    "trace!",
    "debug!",
    "info!",
    "warn!",
    "error!",
    "event!",
    "trace_span!",
    "debug_span!",
    "info_span!",
    "warn_span!",
    "error_span!",
];

/// El único archivo que da el mensaje como campo: lo elige entre cuatro
/// textos fijos (`fn message(..) -> &'static str`), según qué se rechazó.
const MESSAGE_AS_FIELD: &str = "crates/protocol/src/viewer/origin.rs";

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

/// Los argumentos de cada llamada a una macro de registro, con su línea.
fn log_calls(source: &str) -> Vec<(usize, &str)> {
    let mut calls = Vec::new();
    for name in MACROS {
        for (at, _) in source.match_indices(name) {
            let (before, rest) = source.split_at(at);
            let part_of_a_longer_name = before
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
            let arguments = rest
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('('))
                .and_then(until_closing);
            if let (false, Some(arguments)) = (part_of_a_longer_name, arguments) {
                calls.push((before.matches('\n').count() + 1, arguments));
            }
        }
    }
    calls.sort_unstable_by_key(|(line, _)| *line);
    calls
}

/// Lo que hay hasta el paréntesis que cierra, sin contar los que van dentro de
/// un literal de texto.
fn until_closing(text: &str) -> Option<&str> {
    let (mut depth, mut in_text, mut escaped) = (1_usize, false, false);
    for (index, c) in text.char_indices() {
        match (in_text, c) {
            (true, _) if escaped => escaped = false,
            (true, '\\') => escaped = true,
            (_, '"') => in_text = !in_text,
            (false, '(') => depth += 1,
            (false, ')') => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(text.split_at(index).0);
        }
    }
    None
}

/// Por qué una llamada no vale, o `None` si su mensaje es texto fijo.
fn defect(file: &str, arguments: &str) -> Option<&'static str> {
    let mut literals = arguments.split('"').skip(1).step_by(2);
    if literals.any(|literal| literal.contains('{')) {
        return Some("mensaje compuesto con datos");
    }
    let message_field = arguments
        .split(',')
        .any(|argument| argument.trim_start().starts_with("message ="));
    (message_field && file != MESSAGE_AS_FIELD).then_some("mensaje dado como campo")
}

fn defects_in(root: &Path, directory: &str) -> Checked<(usize, Vec<String>)> {
    let mut files = Vec::new();
    rust_files(&root.join(directory), &mut files);
    let (mut calls, mut defects) = (0, Vec::new());
    for path in files {
        let source = fs::read_to_string(&path)?;
        let file = path.strip_prefix(root)?.to_string_lossy();
        let file = file.replace('\\', "/");
        for (line, arguments) in log_calls(&source) {
            calls += 1;
            if let Some(why) = defect(&file, arguments) {
                defects.push(format!("{file}:{line}: {why}"));
            }
        }
    }
    Ok((calls, defects))
}

#[test]
fn no_log_message_in_production_is_built_from_data() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().unwrap();
    let (mut calls, mut defects) = (0, Vec::new());
    for directory in ["crates", "src-tauri/src"] {
        let (seen, found) = defects_in(&root, directory).unwrap();
        calls += seen;
        defects.extend(found);
    }
    assert!(defects.is_empty(), "{defects:#?}");
    // Si el recorrido dejara de encontrar el código, la prueba pasaría en vacío.
    assert!(calls > 100, "solo {calls} llamadas leídas");
}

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
    let found: Vec<_> = log_calls(source)
        .into_iter()
        .map(|(line, arguments)| (line, defect("crates/x/src/y.rs", arguments)))
        .collect();
    assert_eq!(
        found,
        [
            (2, None),
            (3, Some("mensaje compuesto con datos")),
            (4, Some("mensaje compuesto con datos")),
            (5, Some("mensaje dado como campo")),
        ]
    );
    let allowed = log_calls(source)
        .into_iter()
        .filter_map(|(_, arguments)| defect(MESSAGE_AS_FIELD, arguments))
        .count();
    assert_eq!(allowed, 2, "en su archivo, el mensaje como campo se admite");
}
