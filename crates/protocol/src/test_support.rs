//! Soporte compartido por las pruebas de este crate y de los que dependen de
//! él. Solo existe con la característica `testing`, que se activa desde
//! dev-dependencies: no se compila en producción.
use crate::{Error, SourceCase, SourcePreview, codes::Matrix};
use base64::{Engine, prelude::BASE64_STANDARD};
use std::time::Instant;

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

/// Dibuja la matriz como la vería una cámara: fondo claro, margen y escala.
/// Devuelve ancho, alto y luminancia; falla si los módulos no son base64.
pub fn render(
    matrix: &Matrix,
    scale: usize,
    margin: usize,
) -> Result<(usize, usize, Vec<u8>), base64::DecodeError> {
    let packed = BASE64_STANDARD.decode(&matrix.modules)?;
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
    Ok((side, side, luma))
}

/// Las pruebas del dominio leen la hora del sistema; en producción la hora
/// llega por parámetro desde el puerto de reloj.
pub trait SystemTimed {
    /// [`SourceCase::preview_initial_at`] con la hora del sistema.
    fn preview_initial(&self, slots: &[u16]) -> Result<SourcePreview, Error>;
    /// [`SourceCase::preview_request_at`] con la hora del sistema.
    fn preview_request(&self, bytes: &[u8]) -> Result<SourcePreview, Error>;
    /// [`SourceCase::decide_at`] con la hora del sistema.
    fn decide(
        &mut self,
        preview: SourcePreview,
        approve: bool,
        confirm_all: bool,
    ) -> Result<Option<Vec<u8>>, Error>;
}
impl SystemTimed for SourceCase {
    fn preview_initial(&self, slots: &[u16]) -> Result<SourcePreview, Error> {
        self.preview_initial_at(slots, Instant::now())
    }
    fn preview_request(&self, bytes: &[u8]) -> Result<SourcePreview, Error> {
        self.preview_request_at(bytes, Instant::now())
    }
    fn decide(
        &mut self,
        preview: SourcePreview,
        approve: bool,
        confirm_all: bool,
    ) -> Result<Option<Vec<u8>>, Error> {
        self.decide_at(preview, approve, confirm_all, Instant::now())
    }
}
