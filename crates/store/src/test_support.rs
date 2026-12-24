//! Soporte de las pruebas con SQLCipher y disco reales, para este crate y
//! para `sealedlines-desktop`. Solo existe con la característica `testing`,
//! que se activa desde dev-dependencies.
use super::{DiskFiles, SystemClock, SystemEntropy};
use sealedlines_app::ports::Exchange;

pub use super::vault::test_support::raw_connection;

/// Candado único de las pruebas que abren almacenes: los procesos del harness
/// no deben heredar fugazmente bloqueos de otras pruebas.
pub static TEST_LOCK: TestLock = TestLock(std::sync::Mutex::new(()));

/// Serializa las pruebas que abren almacenes. Al primer uso deja además un
/// registro `tracing` vacío y permanente: tracing-core, mientras solo ha visto
/// un registro vivo, fija el interés de un punto de emisión nuevo con el
/// registro del hilo que lo estrena, y si ese hilo no captura el punto queda
/// desactivado para la prueba que sí captura en otro hilo (se perdía
/// `issuance.created` a nivel INFO). Con dos registros vivos ese atajo no se usa.
pub struct TestLock(std::sync::Mutex<()>);
impl TestLock {
    /// Una prueba que falla con el candado tomado lo deja envenenado. El
    /// candado no protege ningún dato, solo el turno: se recupera para que las
    /// demás pruebas no caigan en cascada y oculten el fallo real.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        static ANCHOR: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
        ANCHOR.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Puertos de un caso de uso de intercambio sobre un almacén abierto, con el
/// disco, el reloj y el azar reales.
pub fn exchange<'a, S: ?Sized>(
    store: &'a mut S,
    entropy: &'a mut SystemEntropy,
) -> Exchange<'a, S> {
    Exchange {
        store,
        files: &DiskFiles,
        clock: &SystemClock,
        entropy,
    }
}

/// La misma entrega firmada con un carácter de su firma exterior cambiado:
/// supera el tipo y la forma, no la verificación. `delivery` es el texto
/// compacto de la entrega, cuya firma son sus últimos caracteres.
pub fn with_altered_signature(delivery: &str) -> String {
    /// Distancia al final del carácter que se cambia: dentro de la firma.
    const FROM_END: usize = 12;
    let mut letters: Vec<char> = delivery.chars().collect();
    let cut = letters.len().saturating_sub(FROM_END);
    if let Some(letter) = letters.get_mut(cut) {
        *letter = if *letter == 'A' { 'B' } else { 'A' };
    }
    letters.into_iter().collect()
}
