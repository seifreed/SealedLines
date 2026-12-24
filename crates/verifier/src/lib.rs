//! Núcleo común de «SealedLines Verify»: abre una entrega inicial desde un
//! archivo o desde códigos leídos con la cámara y responde con el veredicto
//! del verificador del dominio, escrito como JSON. No guarda nada, no toca el
//! disco ni la red y no emite ni firma: solo lee.
//!
//! Lo enlazan el puente JNI de Android y la frontera de C de iOS, que solo
//! traducen los tipos de su plataforma: las dos dan el mismo JSON porque lo
//! escribe este crate. Las reglas viven en [`session`].
#![forbid(unsafe_code)]
mod session;

use serde::Serialize;
use session::Session;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Bytes que la interfaz lee de un archivo como máximo: uno más que el
/// límite del formato, para que el exceso lo rechace el dominio.
pub const FILE_LIMIT: usize = session::FILE_LIMIT;
/// Píxeles que admite el lector de códigos en una imagen de cámara.
pub const PIXEL_LIMIT: usize = session::PIXEL_LIMIT;
/// Rechazo interno del verificador móvil: lo que responde la frontera de una
/// plataforma cuando no puede atender una petición.
pub const INTERNAL: &str = r#"{"status":"rejected","code":"MOBILE_INTERNAL"}"#;
/// Respuesta si una proyección no pudiera escribirse como JSON.
const UNWRITABLE: &str = INTERNAL;

/// Proyección como JSON para la interfaz.
fn json(projection: &impl Serialize) -> String {
    serde_json::to_string(projection).unwrap_or_else(|_| UNWRITABLE.to_owned())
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

/// Sesión en curso. Un hilo que fallara con el candado tomado no deja a los
/// demás sin sesión: su estado sigue siendo coherente tras cada operación.
fn current() -> MutexGuard<'static, Option<Answers>> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// [`Answers::open_file`] sobre la sesión del proceso.
pub fn open_file(bytes: &[u8]) -> String {
    current().get_or_insert_default().open_file(bytes)
}

/// [`Answers::scan_frame`] sobre la sesión del proceso.
pub fn scan_frame(width: i64, height: i64, luma: &[u8]) -> String {
    current()
        .get_or_insert_default()
        .scan_frame(width, height, luma)
}

/// [`Answers::compare`] sobre la sesión del proceso.
pub fn compare(reference: &str) -> String {
    current().get_or_insert_default().compare(reference)
}

/// Olvida el recibo comprobado y la lectura en curso del proceso.
pub fn reset() {
    *current() = None;
}
