//! Los dobles en memoria se comportan como lo que sustituyen: el almacén
//! rechaza una etiqueta repetida, los archivos cuentan lo escrito y aplican
//! el límite de lectura, y la puerta olvida la guarda del almacén destruido.
use super::bench::Bench;
use crate::{
    AppError, Mode,
    phrase::Phrase,
    ports::{Clock as _, DuressGuard as _, ExchangeFiles as _, SourceStore as _, StoreGate as _},
    test_support::{MemoryFiles, MemoryGate, internals},
};
use sealedlines_protocol::{Error, SourceCase};
use std::path::Path;
use zeroize::Zeroizing;

/// Expediente emitido con la etiqueta «Destino ficticio».
fn issued(bench: &mut Bench) -> SourceCase {
    let (mut source, preview) = bench.reviewed();
    source.approve(preview, false, bench.clock.now()).unwrap();
    source
}

#[test]
fn port_memory_store_knows_which_labels_are_in_use() {
    let mut bench = Bench::new();
    let first = issued(&mut bench);
    bench.store.save_source(&first, None).unwrap();
    assert!(bench.store.label_in_use("Destino ficticio").unwrap());
    assert!(!bench.store.label_in_use("Otro destino").unwrap());
}

/// Guardar otra vez el mismo expediente no es repetir la etiqueta.
#[test]
fn port_memory_store_saves_the_same_case_again() {
    let mut bench = Bench::new();
    let first = issued(&mut bench);
    bench.store.save_source(&first, None).unwrap();
    assert_eq!(bench.store.save_source(&first, None), Ok(()));
}

#[test]
fn port_memory_store_refuses_a_repeated_label_like_the_real_one() {
    let mut bench = Bench::new();
    let (first, second) = (issued(&mut bench), issued(&mut bench));
    bench.store.save_source(&first, None).unwrap();
    assert_eq!(
        bench.store.save_source(&second, None),
        Err(crate::VaultError::Write)
    );
}

/// Los archivos en memoria cuentan lo escrito y leen hasta el límite, este
/// incluido, como el adaptador de disco.
#[test]
fn port_memory_files_count_what_is_written_and_read_up_to_the_limit() {
    let files = MemoryFiles::default();
    assert_eq!(files.count(), 0);
    let path = Path::new("/entrada/cuatro.slines");
    files.write_new(path, b"abcd").unwrap();
    files
        .write_new(Path::new("/entrada/otro.slines"), b"e")
        .unwrap();
    assert_eq!(files.count(), 2);
    assert_eq!(
        internals::read_bounded(&files, path, 4),
        Ok(b"abcd".to_vec())
    );
    assert_eq!(
        internals::read_bounded(&files, path, 3),
        Err(AppError::Protocol(Error::Limit))
    );
}

/// Destruir el almacén de un modo se lleva su registro de guarda y deja el
/// del otro.
#[test]
fn port_memory_gate_forgets_the_guard_of_the_store_it_destroys() {
    let gate = MemoryGate::default();
    let phrase = Phrase::new(Zeroizing::new("frase sintética de guarda".to_owned())).unwrap();
    for mode in Mode::ALL {
        gate.set_guard(mode, Some(&phrase)).unwrap();
    }
    gate.destroy(Mode::Source).unwrap();
    assert!(!gate.guard_matches(Mode::Source, &phrase));
    assert!(gate.guard_matches(Mode::Viewer, &phrase));
}
