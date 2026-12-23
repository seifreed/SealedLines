//! Única fuente de azar del dominio: identificadores y la clave de emisión,
//! siempre de bibliotecas mantenidas y del generador del sistema. Ninguna
//! regla depende de estos valores: solo deben ser únicos e impredecibles, así
//! que el resto del dominio es determinista. Las sales de las revelaciones
//! las genera la biblioteca de SD-JWT al emitir. Fuera de este módulo no se
//! pide azar (`scripts/architecture.sh` lo comprueba).
use p256::{SecretKey, elliptic_curve::Generate};

/// Identificador nuevo e impredecible (UUID v4), como texto.
pub(crate) fn identifier() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Clave privada P-256 nueva; `None` si el sistema no entrega azar.
pub(crate) fn signing_key() -> Option<SecretKey> {
    SecretKey::try_generate().ok()
}

/// Desplazamiento del tramo en un recibo v2, que la aplicación aún no emite.
/// Entero uniforme en `0..=max`, sin sesgo, del generador criptográfico de
/// `rand` sembrado por el sistema.
#[cfg(feature = "testing")]
pub(crate) fn uniform(max: u16) -> u16 {
    use rand::RngExt;
    rand::rng().random_range(0..=max)
}
