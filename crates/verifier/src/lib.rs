//! Núcleo común de «SealedLines Verify»: abre una entrega inicial desde un
//! archivo o desde códigos leídos con la cámara y responde con el veredicto
//! del verificador del dominio, escrito como JSON. No guarda nada, no toca el
//! disco ni la red y no emite ni firma: solo lee.
//!
//! Lo enlazan el puente JNI de Android y la frontera de C de iOS, que solo
//! traducen los tipos de su plataforma: las dos dan el mismo JSON porque lo
//! escribe este crate. Las reglas viven en [`session`], y la de qué ocurre
//! si una operación falla a medias, en [`answered`].
#![forbid(unsafe_code)]
mod session;

use serde::Serialize;
use session::Session;
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Mutex, MutexGuard, PoisonError},
};

/// Bytes que la interfaz lee de un archivo como máximo: uno más que el
/// límite del formato, para que el exceso lo rechace el dominio.
pub const FILE_LIMIT: usize = session::FILE_LIMIT;
/// Píxeles que admite el lector de códigos en una imagen de cámara.
pub const PIXEL_LIMIT: usize = session::PIXEL_LIMIT;
/// Rechazo interno del verificador móvil: lo que responde este núcleo cuando
/// no puede dar una respuesta (un fallo a media operación, una proyección
/// que no se deja escribir) y lo que responde la frontera de una plataforma
/// cuando no puede atender una petición.
pub const INTERNAL: &str = r#"{"status":"rejected","code":"MOBILE_INTERNAL"}"#;

/// Proyección como JSON para la interfaz.
fn json(projection: &impl Serialize) -> String {
    serde_json::to_string(projection).unwrap_or_else(|_| INTERNAL.to_owned())
}

/// Una sesión de verificación que responde con el JSON de la interfaz.
#[derive(Default)]
pub struct Answers {
    /// Lectura en curso y recibo comprobado.
    session: Session,
}
impl Answers {
    /// Veredicto de un archivo de intercambio.
    pub fn open_file(&mut self, bytes: &[u8]) -> String {
        json(&self.session.open(bytes))
    }
    /// Incorpora los códigos de una imagen de luminancia de la cámara y
    /// devuelve el progreso o el veredicto.
    pub fn scan_frame(&mut self, width: i64, height: i64, luma: &[u8]) -> String {
        json(&self.session.scan(width, height, luma))
    }
    /// Coteja la referencia dictada por la fuente con la del recibo
    /// comprobado.
    pub fn compare(&mut self, reference: &str) -> String {
        json(&self.session.compare(reference))
    }
}

/// Única sesión del proceso: vive en memoria y se vacía con [`reset`].
static CURRENT: Mutex<Option<Answers>> = Mutex::new(None);

/// Sesión en curso. El candado no llega a envenenarse, porque [`answered`]
/// contiene el fallo de una operación antes de soltarlo; si lo hiciera, lo
/// que guarda vale igual, y no deja a los demás hilos sin sesión.
fn current() -> MutexGuard<'static, Option<Answers>> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Respuesta de `operation` sobre la sesión del proceso.
///
/// Un fallo a media operación no sale de aquí como pánico, y esta es la
/// única regla para las dos plataformas: se olvida la sesión, que pudo
/// quedar a medias, y se responde con el rechazo interno. Por eso el estado
/// que el fallo dejó no tiene que ser coherente: nadie vuelve a verlo.
fn answered(operation: impl FnOnce(&mut Answers) -> String) -> String {
    let mut current = current();
    let session = current.get_or_insert_default();
    catch_unwind(AssertUnwindSafe(|| operation(session))).unwrap_or_else(|_| {
        *current = None;
        INTERNAL.to_owned()
    })
}

/// [`Answers::open_file`] sobre la sesión del proceso.
pub fn open_file(bytes: &[u8]) -> String {
    answered(|session| session.open_file(bytes))
}

/// [`Answers::scan_frame`] sobre la sesión del proceso.
pub fn scan_frame(width: i64, height: i64, luma: &[u8]) -> String {
    answered(|session| session.scan_frame(width, height, luma))
}

/// [`Answers::compare`] sobre la sesión del proceso.
pub fn compare(reference: &str) -> String {
    answered(|session| session.compare(reference))
}

/// Olvida el recibo comprobado y la lectura en curso del proceso.
pub fn reset() {
    *current() = None;
}

#[cfg(test)]
mod tests;
