//! Clave pública de un expediente, tal como viaja en un sobre inicial.
use super::{Rejection, decode_exact};
use crate::{Error, limits::COORDINATE_BYTES};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use p256::Sec1Point;
use serde_json::{Value, json};

/// Coordenadas de la clave en formato JWK.
const X: &str = "x";
const Y: &str = "y";

/// Clave pública P-256 de un expediente: sus dos coordenadas afines. Solo
/// sale de un sobre inicial ya leído o de una clave privada, así que quien
/// la tiene la tiene entera: no hay clave a medias que rechazar al verificar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublicKey {
    x: [u8; COORDINATE_BYTES],
    y: [u8; COORDINATE_BYTES],
}

impl PublicKey {
    /// Clave con esas coordenadas afines.
    pub(crate) fn new(x: [u8; COORDINATE_BYTES], y: [u8; COORDINATE_BYTES]) -> Self {
        Self { x, y }
    }
    /// Forma JWK, como viaja en un sobre inicial.
    pub(crate) fn jwk(&self) -> Value {
        let encoded = |coordinate| BASE64_URL_SAFE_NO_PAD.encode(coordinate);
        json!({"kty": "EC", "crv": "P-256", X: encoded(self.x), Y: encoded(self.y)})
    }
    /// Punto sin comprimir (SEC1), que es lo que pide la biblioteca de firma.
    /// Que sea un punto de la curva lo decide ella al verificar.
    pub(crate) fn sec1(&self) -> Vec<u8> {
        Sec1Point::from_affine_coordinates(&self.x.into(), &self.y.into(), false)
            .as_bytes()
            .to_vec()
    }
}

/// Lee la clave de un sobre inicial. El esquema ya exige las dos coordenadas.
pub(super) fn read(key: &Value) -> Result<PublicKey, Rejection> {
    let coordinate = |name: &str| {
        let encoded = key.get(name).and_then(Value::as_str).ok_or(Error::Format)?;
        decode_exact(encoded)
    };
    Ok(PublicKey {
        x: coordinate(X)?,
        y: coordinate(Y)?,
    })
}
