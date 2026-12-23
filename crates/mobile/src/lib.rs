//! Puente JNI de «SealedLines Verify» para Android: abre una entrega inicial
//! desde un archivo o desde códigos leídos con la cámara y devuelve el
//! veredicto del verificador del dominio. No guarda nada, no toca el disco ni
//! la red y no emite ni firma: solo lee.
//!
//! Lo único `unsafe` del crate son los atributos `export_name` que publican
//! las funciones nativas con el nombre que busca la máquina virtual; no hay
//! ningún bloque `unsafe`. Las reglas viven en [`session`], que lo prohíbe.
mod session;

use jni::{
    EnvUnowned,
    errors::{Error, ThrowRuntimeExAndDefault},
    objects::{JByteArray, JClass, JString},
    sys::jint,
};
use serde::Serialize;
use session::Session;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Única sesión del proceso: vive en memoria y se vacía con `reset`.
static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// Respuesta si una proyección no pudiera escribirse como JSON.
const UNWRITABLE: &str =
    r#"{"status":"rejected","code":"MOBILE_INTERNAL","message":"No se pudo mostrar el resultado"}"#;

/// Sesión en curso. Un hilo que fallara con el candado tomado no deja a los
/// demás sin sesión: su estado sigue siendo coherente tras cada operación.
fn session() -> MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Proyección como JSON para la interfaz.
fn json(projection: &impl Serialize) -> String {
    serde_json::to_string(projection).unwrap_or_else(|_| UNWRITABLE.to_owned())
}

/// `Core.fileLimit()`: bytes que la interfaz lee de un archivo como máximo.
/// Uno más que el límite del formato, para que el exceso lo rechace el núcleo.
#[unsafe(export_name = "Java_org_sealedlines_verify_Core_fileLimit")]
pub extern "system" fn file_limit<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> jint {
    jint::try_from(session::FILE_LIMIT).unwrap_or(jint::MAX)
}

/// `Core.pixelLimit()`: píxeles que admite el lector en una imagen de cámara.
#[unsafe(export_name = "Java_org_sealedlines_verify_Core_pixelLimit")]
pub extern "system" fn pixel_limit<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> jint {
    jint::try_from(session::PIXEL_LIMIT).unwrap_or(jint::MAX)
}

/// `Core.openFile(byte[])`: veredicto de un archivo de intercambio.
#[unsafe(export_name = "Java_org_sealedlines_verify_Core_openFile")]
pub extern "system" fn open_file<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    bytes: JByteArray<'caller>,
) -> JString<'caller> {
    env.with_env(|env| -> Result<_, Error> {
        let bytes = env.convert_byte_array(&bytes)?;
        let report = session().get_or_insert_default().open(&bytes);
        JString::from_str(env, json(&report))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Core.scanFrame(int, int, byte[])`: incorpora los códigos de una imagen
/// de luminancia de la cámara y devuelve el progreso o el veredicto.
#[unsafe(export_name = "Java_org_sealedlines_verify_Core_scanFrame")]
pub extern "system" fn scan_frame<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    width: jint,
    height: jint,
    luma: JByteArray<'caller>,
) -> JString<'caller> {
    env.with_env(|env| -> Result<_, Error> {
        let luma = env.convert_byte_array(&luma)?;
        let scan =
            session()
                .get_or_insert_default()
                .scan(i64::from(width), i64::from(height), &luma);
        JString::from_str(env, json(&scan))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Core.compare(String)`: coteja la referencia dictada por la fuente con la
/// del recibo comprobado.
#[unsafe(export_name = "Java_org_sealedlines_verify_Core_compare")]
pub extern "system" fn compare<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    reference: JString<'caller>,
) -> JString<'caller> {
    env.with_env(|env| -> Result<_, Error> {
        let reference = reference.try_to_string(env)?;
        let compared = session().get_or_insert_default().compare(&reference);
        JString::from_str(env, json(&compared))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Core.reset()`: olvida el recibo comprobado y la lectura en curso.
#[unsafe(export_name = "Java_org_sealedlines_verify_Core_reset")]
pub extern "system" fn reset<'caller>(_env: EnvUnowned<'caller>, _class: JClass<'caller>) {
    *session() = None;
}
