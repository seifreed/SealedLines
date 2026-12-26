//! Marcadores de WhatsApp contra una tabla escrita a mano, `data/markers.txt`:
//! cada marcador de cada idioma y formato, tal como lo exporta la aplicación,
//! leído por la vía pública del importador. La tabla no sale de las listas del
//! código: si se borra una entrada de ellas, su línea de la tabla deja de ser
//! barrera (o de avisar) y la prueba falla.
use sealedlines_protocol::transcript::{ImportSession, Warning};

const TABLE: &str = include_str!("data/markers.txt");
const DIRECTION_MARK: char = '\u{200e}';

/// Líneas que la tabla debe traer de cada lista. Vaciarla o recortarla falla.
const ROWS: [(&str, usize); 7] = [
    ("whole", 102),
    ("attached", 9),
    ("suffix", 8),
    ("location", 7),
    ("edited", 8),
    ("no-barrier", 19),
    ("no-edited", 6),
];
/// Listas cuyos marcadores impiden que el mensaje entre en un tramo.
const BARRIERS: [&str; 4] = ["whole", "attached", "suffix", "location"];

/// Una línea de la tabla.
struct Case {
    list: &'static str,
    ios: bool,
    body: String,
}
impl Case {
    /// El cuerpo sin la marca con la que iOS señala lo que escribe la
    /// aplicación: ahí solo decide la lista.
    fn unmarked(&self) -> &str {
        self.body.trim_start_matches(DIRECTION_MARK)
    }
}

/// Los ayudantes devuelven el fallo; la prueba decide detenerse con él.
type Checked<T> = Result<T, String>;

fn cases() -> Checked<Vec<Case>> {
    TABLE
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<_> = line.splitn(4, " | ").collect();
            let [list, profile @ ("android" | "ios"), _language, body] = fields[..] else {
                return Err(format!("línea sin sus cuatro campos: {line}"));
            };
            Ok(Case {
                list,
                ios: profile == "ios",
                body: body
                    .replace("\\u200e", "\u{200e}")
                    .replace("\\u00a0", "\u{a0}"),
            })
        })
        .collect()
}

/// Las líneas de esas listas, que no pueden faltar.
fn of(lists: &[&str]) -> Checked<Vec<Case>> {
    let chosen: Vec<_> = cases()?
        .into_iter()
        .filter(|case| lists.contains(&case.list))
        .collect();
    if chosen.is_empty() {
        return Err(format!("la tabla no trae nada de {lists:?}"));
    }
    Ok(chosen)
}

/// Lo que el importador dice de un mensaje.
struct Read {
    barrier: bool,
    edited: bool,
    text: String,
}

/// El mensaje de Iris con ese cuerpo, leído de una exportación de su perfil.
fn read(ios: bool, body: &str) -> Checked<Read> {
    let line = if ios {
        format!("[21/12/26, 9:15:00] Iris: {body}")
    } else {
        format!("21/12/26, 9:15 - Iris: {body}")
    };
    let session = ImportSession::parse(line.as_bytes()).map_err(|error| error.code())?;
    let [record] = session.records() else {
        return Err(format!("se esperaba un solo registro: {line}"));
    };
    if record.label.as_deref() != Some("Iris") {
        return Err(format!("el mensaje no es de Iris: {line}"));
    }
    Ok(Read {
        barrier: record.is_barrier(),
        edited: record.warnings.contains(&Warning::Edited),
        text: record.text.clone(),
    })
}

#[test]
fn imp22_table_brings_every_marker_of_each_list_once() {
    let cases = cases().unwrap();
    for (list, rows) in ROWS {
        let found = cases.iter().filter(|case| case.list == list).count();
        assert_eq!(found, rows, "{list}");
    }
    assert_eq!(
        cases.len(),
        ROWS.iter().map(|(_, rows)| rows).sum::<usize>()
    );
    let mut written: Vec<_> = cases
        .iter()
        .map(|case| (case.list, case.unmarked().to_lowercase()))
        .collect();
    written.sort();
    written.dedup();
    assert_eq!(written.len(), cases.len(), "hay líneas repetidas");
}

#[test]
fn imp22_every_marker_of_the_table_is_a_barrier() {
    for case in of(&BARRIERS).unwrap() {
        let (list, body) = (case.list, &case.body);
        assert!(read(case.ios, body).unwrap().barrier, "{list}: {body}");
        assert!(
            read(case.ios, case.unmarked()).unwrap().barrier,
            "{list}, sin la marca: {body}"
        );
    }
}

#[test]
fn imp22_every_edit_mark_of_the_table_warns_and_keeps_the_message() {
    for case in of(&["edited"]).unwrap() {
        let record = read(case.ios, &case.body).unwrap();
        assert!(record.edited, "{}", case.body);
        assert!(!record.barrier, "{}", case.body);
        assert_eq!(record.text, case.body);
    }
}

#[test]
fn imp22_lookalikes_of_the_table_are_not_markers() {
    for case in of(&["no-barrier"]).unwrap() {
        assert!(
            !read(case.ios, &case.body).unwrap().barrier,
            "{}",
            case.body
        );
    }
    for case in of(&["no-edited"]).unwrap() {
        let record = read(case.ios, &case.body).unwrap();
        assert!(!record.edited, "{}", case.body);
    }
}
