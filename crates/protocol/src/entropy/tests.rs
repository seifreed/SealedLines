//! El azar del dominio sale entero de la fuente inyectada: sus bytes llegan
//! tal cual a las bibliotecas y, si la fuente falla, no se construye nada.
use super::*;

/// Entrega bytes consecutivos a partir del que se le da: deja ver qué bytes
/// recibe cada biblioteca. No es azar y no se usa para generar claves.
struct Counting(u8);
impl Entropy for Counting {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), EntropyUnavailable> {
        for byte in bytes {
            *byte = self.0;
            self.0 = self.0.wrapping_add(1);
        }
        Ok(())
    }
}

/// Fuente de la que el sistema no entrega nada.
struct Unavailable;
impl Entropy for Unavailable {
    fn fill(&mut self, _bytes: &mut [u8]) -> Result<(), EntropyUnavailable> {
        Err(EntropyUnavailable)
    }
}

#[test]
fn nothing_is_built_when_the_source_gives_no_entropy() {
    assert_eq!(identifier(&mut Unavailable), Err(EntropyUnavailable));
    assert!(matches!(
        signing_key(&mut Unavailable),
        Err(EntropyUnavailable)
    ));
    assert_eq!(uniform(&mut Unavailable, 13), Err(EntropyUnavailable));
}

#[test]
fn injected_source_hands_its_bytes_in_order_whatever_the_library_asks_for() {
    let mut source = Counting(1);
    let mut injected = Injected(&mut source);
    assert_eq!(
        injected.try_next_u32(),
        Ok(u32::from_le_bytes([1, 2, 3, 4]))
    );
    assert_eq!(
        injected.try_next_u64(),
        Ok(u64::from_le_bytes([5, 6, 7, 8, 9, 10, 11, 12]))
    );
    let mut bytes = [0; 3];
    assert_eq!(injected.try_fill_bytes(&mut bytes), Ok(()));
    assert_eq!(bytes, [13, 14, 15]);
}

#[test]
fn injected_source_that_fails_gives_no_number_and_no_bytes() {
    let mut source = Unavailable;
    let mut injected = Injected(&mut source);
    assert_eq!(injected.try_next_u32(), Err(EntropyUnavailable));
    assert_eq!(injected.try_next_u64(), Err(EntropyUnavailable));
    assert_eq!(
        injected.try_fill_bytes(&mut [0; 4]),
        Err(EntropyUnavailable)
    );
}

/// El identificador es un UUID v4 hecho con los bytes de la fuente: los
/// mismos bytes dan el mismo y otros dan otro.
#[test]
fn identifier_is_a_version_four_uuid_made_of_the_source_bytes() {
    let first = identifier(&mut Counting(0)).unwrap();
    assert_eq!(first, "00010203-0405-4607-8809-0a0b0c0d0e0f");
    assert_eq!(identifier(&mut Counting(0)), Ok(first.clone()));
    assert_ne!(identifier(&mut Counting(1)), Ok(first));
}

#[test]
fn uniform_offset_never_leaves_its_range() {
    for max in [0, 1, 13, 240] {
        for seed in 0..32 {
            assert!(uniform(&mut Counting(seed), max).unwrap() <= max);
        }
    }
}

#[test]
fn unavailable_entropy_is_written_as_its_fixed_name() {
    assert_eq!(EntropyUnavailable.to_string(), "ENTROPY_UNAVAILABLE");
}
