//! Puente JNI de «SealedLines Verify» para Android: abre una entrega inicial
//! desde un archivo o desde códigos leídos con la cámara y devuelve el
//! veredicto del verificador del dominio. No guarda nada, no toca el disco ni
//! la red y no emite ni firma: solo lee.
//!
//! Lo único `unsafe` del crate son los atributos `export_name` que publican
//! las funciones nativas con el nombre que busca la máquina virtual; no hay
//! ningún bloque `unsafe`. Las reglas y el JSON de cada respuesta son de
//! `sealedlines-verifier`, el mismo núcleo que enlaza el verificador de iOS.
//!
//! Lo que llega como excepción de Java es lo que falla al traducir los
//! tipos (una matriz o una cadena que la máquina virtual no entrega). Un
//! fallo del núcleo a media operación no: el núcleo lo contiene, olvida la
//! sesión y responde con el rechazo `MOBILE_INTERNAL`, igual que en iOS.
use jni::{
    EnvUnowned,
    errors::{Error, ThrowRuntimeExAndDefault},
    objects::{JByteArray, JClass, JString},
    sys::jint,
};
use sealedlines_verifier as verifier;

/// `Core.fileLimit()`: bytes que la interfaz lee de un archivo como máximo.
/// Uno más que el límite del formato, para que el exceso lo rechace el núcleo.
#[unsafe(export_name = "Java_org_sealedlines_verify_Core_fileLimit")]
pub extern "system" fn file_limit<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> jint {
    jint::try_from(verifier::FILE_LIMIT).unwrap_or(jint::MAX)
}

/// `Core.pixelLimit()`: píxeles que admite el lector en una imagen de cámara.
#[unsafe(export_name = "Java_org_sealedlines_verify_Core_pixelLimit")]
pub extern "system" fn pixel_limit<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> jint {
    jint::try_from(verifier::PIXEL_LIMIT).unwrap_or(jint::MAX)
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
        JString::from_str(env, verifier::open_file(&bytes))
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
        let scan = verifier::scan_frame(i64::from(width), i64::from(height), &luma);
        JString::from_str(env, scan)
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
        JString::from_str(env, verifier::compare(&reference))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Core.reset()`: olvida el recibo comprobado y la lectura en curso.
#[unsafe(export_name = "Java_org_sealedlines_verify_Core_reset")]
pub extern "system" fn reset<'caller>(_env: EnvUnowned<'caller>, _class: JClass<'caller>) {
    verifier::reset();
}

#[cfg(test)]
mod tests;
