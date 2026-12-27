//! Lo que el borrado no pudo mirar consta siempre y nunca es un éxito
//! (auditoría 8, menor 10).
use super::*;
use sealedlines_diagnostics::testing::{capture, named};

/// Lo visto al recorrer una carpeta: un archivo del almacén y nada sin leer.
fn seen() -> Found {
    Found {
        files: vec![PathBuf::from("source.db")],
        folders: Vec::new(),
        complete: true,
        unread: Vec::new(),
    }
}

/// La segunda mirada, tras tomar el bloqueo, sustituye a la primera.
#[test]
fn second_look_replaces_the_first() {
    let again = Found {
        files: vec![PathBuf::from("source.db"), PathBuf::from("source.db.lock")],
        ..seen()
    };
    let (found, events) = capture(|| seen().looked_again(Ok(again)));
    assert_eq!(found.files.len(), 2);
    assert!(found.complete);
    assert!(events.is_empty());
}

/// Si la segunda mirada falla se sigue con lo que se vio la primera, pero
/// el fallo consta y el recorrido deja de darse por completo: antes se
/// descartaba sin anotarlo y el borrado podía pasar por limpio sin haber
/// visto el bloqueo recién creado.
#[test]
fn failed_second_look_is_noted_and_is_no_longer_complete() {
    let denied = std::io::Error::from(ErrorKind::PermissionDenied);
    let (found, events) = capture(|| seen().looked_again(Err(denied)));
    assert_eq!(found.files, [PathBuf::from("source.db")]);
    assert!(!found.complete);
    let failed = named(&events, "vault.wipe_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["step"], "enumerate");
    assert_eq!(failed[0]["level"], "WARN");
    assert_eq!(found.nothing_found(), Err(VaultError::Wipe));
    assert_eq!(
        Left::default().outcome(found.complete),
        Err(VaultError::Wipe)
    );
}

/// Cada entrada que no se dejó leer deja su evento, con el tipo del fallo y
/// sin el nombre de la entrada.
#[test]
fn entries_that_could_not_be_read_are_noted_one_by_one() {
    let found = Found {
        complete: false,
        unread: vec![ErrorKind::PermissionDenied, ErrorKind::Other],
        ..seen()
    };
    let ((), events) = capture(|| found.report_unread());
    let failed = named(&events, "vault.wipe_failed");
    assert_eq!(failed.len(), 2);
    for event in &failed {
        assert_eq!(event["step"], "entry");
        assert_eq!(event["error_code"], VaultError::Wipe.code());
    }
    assert!(!format!("{events:?}").contains("source.db"));
}

/// Sin nada sin leer no se anota nada.
#[test]
fn complete_listing_notes_nothing() {
    let ((), events) = capture(|| seen().report_unread());
    assert!(events.is_empty());
}

/// La familia de un almacén ficticio en `folder`.
fn family(store: &Path) -> StoreFiles<'_> {
    StoreFiles::of(store).unwrap()
}

/// Una entrada de carpeta con el nombre `name`, que es o no una carpeta.
fn listed(name: &str, is_folder: std::io::Result<bool>) -> std::io::Result<Listed> {
    Ok(Listed {
        name: name.into(),
        path: PathBuf::from("datos").join(name),
        is_folder,
    })
}

/// Solo cuenta lo que empieza por el nombre del almacén, cada cosa en su
/// lista: archivos y enlaces por un lado, carpetas por otro.
#[test]
fn listing_keeps_what_carries_the_store_name_and_tells_folders_apart() {
    let store = PathBuf::from("datos").join("source.db");
    let found = family(&store).gather(
        [
            listed("viewer.db", Ok(false)),
            // Lo lleva dentro, pero no empieza por él: no es del almacén.
            listed("copia-de-source.db", Ok(false)),
            listed("source.db", Ok(false)),
            listed("source.db.lock", Ok(true)),
            listed("otra", Ok(true)),
        ]
        .into_iter(),
    );
    assert_eq!(found.files, std::slice::from_ref(&store));
    assert_eq!(found.folders, [store.with_added_extension("lock")]);
    assert!(found.complete);
    assert!(found.unread.is_empty());
}

/// Una entrada que no se deja leer no corta el recorrido: lo que viene
/// detrás se sigue viendo, y el recorrido deja de ser completo.
#[test]
fn entry_that_cannot_be_read_leaves_the_listing_incomplete_and_goes_on() {
    let store = PathBuf::from("datos").join("source.db");
    let denied = std::io::Error::from(ErrorKind::PermissionDenied);
    let found = family(&store).gather([Err(denied), listed("source.db", Ok(false))].into_iter());
    assert_eq!(found.files, [store]);
    assert!(!found.complete);
    assert_eq!(found.unread, [ErrorKind::PermissionDenied]);
}

/// Una entrada del almacén de la que no se sabe qué es se trata como
/// archivo, para intentar destruirla, y consta que no se pudo mirar.
#[test]
fn entry_of_unknown_kind_is_taken_for_a_file_and_noted() {
    let store = PathBuf::from("datos").join("source.db");
    let unknown = Err(std::io::Error::from(ErrorKind::Interrupted));
    let found = family(&store).gather([listed("source.db", unknown)].into_iter());
    assert_eq!(found.files, [store]);
    assert!(found.folders.is_empty());
    assert!(!found.complete);
    assert_eq!(found.unread, [ErrorKind::Interrupted]);
}

/// El almacén va el primero, esté donde esté en la carpeta.
#[test]
fn store_is_destroyed_before_its_companions() {
    let store = PathBuf::from("source.db");
    let found = Found {
        files: vec![
            PathBuf::from("source.db-wal"),
            PathBuf::from("source.db.guard"),
            store.clone(),
        ],
        ..seen()
    };
    assert_eq!(
        found.files_store_first(&store),
        [
            &store,
            &PathBuf::from("source.db-wal"),
            &PathBuf::from("source.db.guard")
        ]
    );
}

/// Si no se vio nada del almacén pero alguna entrada no se dejó leer, el
/// borrado no es un éxito y cada entrada consta.
#[test]
fn nothing_found_with_unread_entries_is_noted_and_is_not_a_success() {
    let temp = crate::tests::shared::private_temp();
    let store = temp.path().join("source.db");
    let listed = Found {
        files: Vec::new(),
        complete: false,
        unread: vec![ErrorKind::PermissionDenied],
        ..seen()
    };
    let (result, events) = capture(|| {
        destroy_found(&family(&store), listed, || {
            unreachable!("no se vuelve a mirar")
        })
    });
    assert_eq!(result, Err(VaultError::Wipe));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["step"], "entry");
    assert_eq!(events[0]["error_type"], "PermissionDenied");
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
}

/// Lo que la segunda mirada no pudo leer consta, y aunque todo lo visto se
/// destruya el borrado no se da por completo.
#[test]
fn unread_entries_of_the_second_look_are_noted_after_destroying_what_was_seen() {
    let temp = crate::tests::shared::private_temp();
    let store = temp.path().join("source.db");
    std::fs::write(&store, b"SINTETICO").unwrap();
    let first = Found {
        files: vec![store.clone()],
        ..seen()
    };
    let again = Found {
        files: vec![store.with_added_extension("lock"), store.clone()],
        complete: false,
        unread: vec![ErrorKind::Other],
        ..seen()
    };
    let (result, events) = capture(|| destroy_found(&family(&store), first, || Ok(again)));
    assert_eq!(result, Err(VaultError::Wipe));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["step"], "entry");
    assert_eq!(events[0]["error_type"], "Other");
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
}

/// Sobrescribir deja ceros en todo el archivo, sin cambiar su tamaño: un
/// byte, un bloque justo y un bloque y un byte.
#[test]
fn overwriting_zeroes_every_byte_whatever_the_size() {
    let temp = crate::tests::shared::private_temp();
    for size in [1, WIPE_BLOCK_BYTES, WIPE_BLOCK_BYTES + 1] {
        let file = temp.path().join("archivo");
        std::fs::write(&file, vec![0xA5_u8; size]).unwrap();
        overwrite(&file).unwrap();
        let bytes = std::fs::read(&file).unwrap();
        assert_eq!(bytes.len(), size);
        assert!(bytes.iter().all(|byte| *byte == 0), "{size}");
    }
}

/// Sobrescribir no sigue un enlace: lo que hay al otro lado no es del almacén.
#[cfg(unix)]
#[test]
fn overwriting_does_not_follow_a_link() {
    let temp = crate::tests::shared::private_temp();
    let outside = temp.path().join("ajeno.txt");
    std::fs::write(&outside, b"contenido ajeno").unwrap();
    let link = temp.path().join("enlace");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    assert!(overwrite(&link).is_err());
    assert_eq!(std::fs::read(&outside).unwrap(), b"contenido ajeno");
}

/// Lo que ya no está cuando se va a destruir cuenta como destruido, sin
/// dejar constancia de ningún fallo.
#[test]
fn file_or_folder_that_is_already_gone_counts_as_destroyed_in_silence() {
    let temp = crate::tests::shared::private_temp();
    let absent = temp.path().join("source.db-wal");
    let (gone, events) = capture(|| {
        (
            matches!(destroy_file(&absent), Remnant::Gone),
            matches!(remove_empty_folder(&absent), Remnant::Gone),
        )
    });
    assert_eq!(gone, (true, true));
    assert!(events.is_empty(), "{events:?}");
}

/// Restos sobrescritos y contenido que aún se abre no dan el mismo
/// resultado, y basta un archivo vivo para que no sea solo «restos».
#[test]
fn live_content_outweighs_overwritten_residue() {
    let mut left = Left::default();
    assert_eq!(left.outcome(true), Ok(()));
    left.note(Remnant::Gone);
    assert_eq!(left.outcome(true), Ok(()));
    left.note(Remnant::Overwritten);
    assert_eq!(left.outcome(true), Err(VaultError::WipeResidue));
    left.note(Remnant::Live);
    assert_eq!(left.outcome(true), Err(VaultError::Wipe));
    let mut only_live = Left::default();
    only_live.note(Remnant::Live);
    assert_eq!(only_live.outcome(true), Err(VaultError::Wipe));
}
