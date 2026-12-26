//! El archivo de un almacén a medio crear: qué se retira si la creación no
//! termina, qué queda si termina y qué se hace con restos anteriores.
use super::*;
use crate::tests::shared::private_temp;
use sealedlines_diagnostics::testing::capture;

/// Nombres de lo que hay en `root`, ordenados.
fn names(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Una creación que no termina no deja ni el archivo ni la marca.
#[test]
fn creation_that_is_dropped_unfinished_removes_the_file_and_then_the_mark() {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let (unfinished, events) = capture(|| create_store_file(&path, Mode::Source).unwrap());
    assert_eq!(names(temp.path()), ["source.db", "source.db.unfinished"]);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
    let ((), dropped) = capture(|| drop(unfinished));
    assert!(names(temp.path()).is_empty());
    assert!(events.is_empty() && dropped.is_empty());
}

/// Una creación terminada conserva el archivo y retira solo la marca.
#[test]
fn creation_that_finishes_keeps_the_file_and_removes_only_the_mark() {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let mut unfinished = create_store_file(&path, Mode::Source).unwrap();
    unfinished.finish().unwrap();
    drop(unfinished);
    assert_eq!(names(temp.path()), ["source.db"]);
}

/// Si el archivo a medias no se deja retirar, consta, y la marca se queda:
/// mientras haya algo con el nombre del almacén debe constar que no lo es.
#[test]
fn rollback_that_cannot_remove_the_file_is_noted_and_keeps_the_mark() {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    let mark = unfinished_mark(&path);
    std::fs::create_dir(&path).unwrap();
    std::fs::write(&mark, b"").unwrap();
    let ((), events) = capture(|| drop(Unfinished::new(&path, mark)));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "vault.create_rollback_failed");
    assert_eq!(events[0]["level"], "ERROR");
    assert_eq!(events[0]["error_code"], "VAULT_OPEN");
    assert_eq!(names(temp.path()), ["source.db", "source.db.unfinished"]);
}

/// Con el bloqueo ya tomado se vuelve a mirar: un almacén terminado que
/// apareció entretanto ni se sustituye ni se retira al fallar.
#[test]
fn finished_store_in_place_is_refused_and_left_as_it_was() {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    std::fs::write(&path, b"ALMACEN_TERMINADO_SINTETICO").unwrap();
    let (result, events) = capture(|| create_store_file(&path, Mode::Source).map(drop));
    assert_eq!(result, Err(VaultError::Exists));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "vault.create_rejected");
    assert_eq!(events[0]["error_code"], "VAULT_EXISTS");
    assert_eq!(names(temp.path()), ["source.db"]);
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"ALMACEN_TERMINADO_SINTETICO"
    );
}

/// Lo que dejó una creación interrumpida (archivo a medias y su diario) se
/// retira antes de crear el archivo nuevo, vacío.
#[test]
fn leftovers_of_an_interrupted_creation_are_removed_with_their_journal() {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    std::fs::write(unfinished_mark(&path), b"").unwrap();
    std::fs::write(&path, b"A_MEDIAS").unwrap();
    std::fs::write(temp.path().join("source.db-journal"), b"DIARIO_A_MEDIAS").unwrap();
    let unfinished = create_store_file(&path, Mode::Source).unwrap();
    assert_eq!(names(temp.path()), ["source.db", "source.db.unfinished"]);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
    drop(unfinished);
}

/// Un resto que no se deja retirar detiene la creación con el fallo del
/// disco, no con «ya existe», y no se toca.
#[test]
fn leftover_that_cannot_be_removed_stops_the_creation_as_a_disk_failure() {
    let temp = private_temp();
    let path = temp.path().join("source.db");
    std::fs::write(unfinished_mark(&path), b"").unwrap();
    std::fs::create_dir(&path).unwrap();
    let (result, events) = capture(|| create_store_file(&path, Mode::Source).map(drop));
    assert_eq!(result, Err(VaultError::Open));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "vault.create_rejected");
    assert_eq!(events[0]["error_code"], "VAULT_OPEN");
    assert!(path.is_dir());
}
