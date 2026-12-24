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
