//! El almacén en memoria cumple la misma restricción que el real: guardar
//! dos expedientes con la misma etiqueta falla.
use super::bench::Bench;
use crate::ports::{Clock as _, SourceStore as _};
use sealedlines_protocol::SourceCase;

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
