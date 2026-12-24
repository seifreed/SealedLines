//! Frontera de C de «SealedLines Verify» para iOS: las siete funciones de
//! `mobile/ios/Core/sealedlines.h`. Solo traduce punteros y longitudes; las
//! reglas y el JSON de cada respuesta son de `sealedlines-verifier`, el mismo
//! núcleo que enlaza el puente JNI de Android.
//!
//! Nada de lo que llegue por la frontera provoca comportamiento indefinido
//! que este lado pueda evitar: un puntero nulo con longitud, una longitud que
//! no cabe en memoria y un texto que no es UTF-8 se responden con
//! [`verifier::INTERNAL`], el rechazo `MOBILE_INTERNAL` que la interfaz ya
//! conoce. Es también lo que responde el núcleo si una operación falla a
//! medias, tras olvidar la sesión: esa regla es suya, la misma en Android.
//! Ninguna función devuelve un puntero nulo.
use sealedlines_verifier as verifier;
use std::{
    ffi::{CString, c_char},
    panic::{UnwindSafe, catch_unwind},
    slice, str,
};

/// Cadena de C que pasa a ser de quien llama, hasta que la devuelva con
/// [`sealedlines_string_free`]. El JSON del núcleo no lleva bytes nulos; si
/// los llevara, se responde con el rechazo interno.
fn handed(json: String) -> *mut c_char {
    CString::new(json)
        .or_else(|_| CString::new(verifier::INTERNAL))
        .unwrap_or_default()
        .into_raw()
}

/// Respuesta de `action`, o el rechazo interno si no da ninguna. El núcleo ya
/// contiene sus propios fallos y olvida la sesión que dejaron a medias; lo
/// que se contiene aquí es un pánico de esta frontera, que no toca la sesión
/// y tampoco puede cruzar a C.
fn guarded(action: impl FnOnce() -> Option<String> + UnwindSafe) -> *mut c_char {
    let json = catch_unwind(action).unwrap_or_default();
    handed(json.unwrap_or_else(|| verifier::INTERNAL.to_owned()))
}

/// Bytes de quien llama, prestados mientras dura la llamada. `None` si el
/// puntero es nulo con una longitud distinta de cero o si la longitud no
/// puede ser la de ningún bloque de memoria.
///
/// # Safety
///
/// Si `bytes` no es nulo y `length` no supera `isize::MAX`, apunta a `length`
/// bytes legibles que nadie modifica mientras viva el préstamo.
unsafe fn borrowed<'call>(bytes: *const u8, length: usize) -> Option<&'call [u8]> {
    if length == 0 {
        // Un bloque vacío puede venir con puntero nulo: no se lee nada.
        return Some(&[]);
    }
    if bytes.is_null() || isize::try_from(length).is_err() {
        return None;
    }
    // SAFETY: `bytes` no es nulo y `length` cabe en `isize`, comprobado
    // arriba; que apunte a `length` bytes legibles y sin modificar durante el
    // préstamo es el contrato de esta función. `u8` no exige alineación.
    Some(unsafe { slice::from_raw_parts(bytes, length) })
}

/// Bytes que la interfaz lee de un archivo como máximo. Uno más que el límite
/// del formato, para que el exceso lo rechace el núcleo.
#[unsafe(no_mangle)]
pub extern "C" fn sealedlines_file_limit() -> i64 {
    i64::try_from(verifier::FILE_LIMIT).unwrap_or(i64::MAX)
}

/// Píxeles que admite el lector en una imagen de cámara.
#[unsafe(no_mangle)]
pub extern "C" fn sealedlines_pixel_limit() -> i64 {
    i64::try_from(verifier::PIXEL_LIMIT).unwrap_or(i64::MAX)
}

/// Veredicto de un archivo de intercambio.
///
/// # Safety
///
/// Si `bytes` no es nulo y `length` no supera `isize::MAX`, apunta a `length`
/// bytes legibles que nadie modifica durante la llamada.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sealedlines_open_file(bytes: *const u8, length: usize) -> *mut c_char {
    // SAFETY: el contrato de esta función es el de `borrowed`, y el préstamo
    // no sobrevive a la llamada.
    let bytes = unsafe { borrowed(bytes, length) };
    guarded(|| bytes.map(verifier::open_file))
}

/// Incorpora los códigos de una imagen de luminancia de la cámara y devuelve
/// el progreso o el veredicto. Una longitud distinta de `width * height` la
/// rechaza el lector con su aviso, como en Android.
///
/// # Safety
///
/// Si `luma` no es nulo y `length` no supera `isize::MAX`, apunta a `length`
/// bytes legibles que nadie modifica durante la llamada.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sealedlines_scan_frame(
    width: u32,
    height: u32,
    luma: *const u8,
    length: usize,
) -> *mut c_char {
    // SAFETY: el contrato de esta función es el de `borrowed`, y el préstamo
    // no sobrevive a la llamada.
    let luma = unsafe { borrowed(luma, length) };
    guarded(|| luma.map(|luma| verifier::scan_frame(i64::from(width), i64::from(height), luma)))
}

/// Coteja la referencia dictada por la fuente, en UTF-8, con la del recibo
/// comprobado.
///
/// # Safety
///
/// Si `text_utf8` no es nulo y `length` no supera `isize::MAX`, apunta a
/// `length` bytes legibles que nadie modifica durante la llamada.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sealedlines_compare(text_utf8: *const u8, length: usize) -> *mut c_char {
    // SAFETY: el contrato de esta función es el de `borrowed`, y el préstamo
    // no sobrevive a la llamada.
    let text = unsafe { borrowed(text_utf8, length) };
    guarded(|| {
        let reference = str::from_utf8(text?).ok()?;
        Some(verifier::compare(reference))
    })
}

/// Olvida el recibo comprobado y la lectura en curso.
#[unsafe(no_mangle)]
pub extern "C" fn sealedlines_reset() {
    verifier::reset();
}

/// Libera una respuesta de este núcleo. Un puntero nulo no hace nada.
///
/// # Safety
///
/// `answer` es nulo o una respuesta de este núcleo que aún no se ha liberado,
/// sin modificar; después de la llamada no se vuelve a usar.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sealedlines_string_free(answer: *mut c_char) {
    if answer.is_null() {
        return;
    }
    // SAFETY: `answer` no es nulo y, por el contrato de esta función, salió de
    // `CString::into_raw` en `handed` y nadie lo ha liberado ni ha cambiado su
    // longitud.
    drop(unsafe { CString::from_raw(answer) });
}

#[cfg(test)]
mod tests;
