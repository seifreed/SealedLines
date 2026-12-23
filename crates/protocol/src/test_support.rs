//! Soporte compartido por las pruebas del crate. No se compila en producción.
use crate::codes::Matrix;
use base64::{Engine, prelude::BASE64_STANDARD};

// Los procesos del harness no deben heredar fugazmente bloqueos de otras pruebas.
pub(crate) static TEST_LOCK: TestLock = TestLock(std::sync::Mutex::new(()));

/// Serializa las pruebas que abren almacenes. Al primer uso deja además un
/// registro `tracing` vacío y permanente: tracing-core, mientras solo ha visto
/// un registro vivo, fija el interés de un punto de emisión nuevo con el
/// registro del hilo que lo estrena, y si ese hilo no captura el punto queda
/// desactivado para la prueba que sí captura en otro hilo (se perdía
/// `issuance.created` a nivel INFO). Con dos registros vivos ese atajo no se usa.
pub(crate) struct TestLock(std::sync::Mutex<()>);
impl TestLock {
    /// Una prueba que falla con el candado tomado lo deja envenenado. El
    /// candado no protege ningún dato, solo el turno: se recupera para que las
    /// demás pruebas no caigan en cascada y oculten el fallo real.
    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        static ANCHOR: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
        ANCHOR.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Dibuja la matriz como la vería una cámara: fondo claro, margen y escala.
pub(crate) fn render(matrix: &Matrix, scale: usize, margin: usize) -> (usize, usize, Vec<u8>) {
    let packed = BASE64_STANDARD.decode(&matrix.modules).unwrap();
    let side = matrix.size * scale + 2 * margin;
    let mut luma = vec![235u8; side * side];
    for y in 0..matrix.size {
        for x in 0..matrix.size {
            let i = y * matrix.size + x;
            if packed[i / 8] & (0x80 >> (i % 8)) != 0 {
                for dy in 0..scale {
                    for dx in 0..scale {
                        luma[(margin + y * scale + dy) * side + margin + x * scale + dx] = 20;
                    }
                }
            }
        }
    }
    (side, side, luma)
}
