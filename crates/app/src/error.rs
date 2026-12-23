//! Errores de la aplicación y de sus puertos: un código estable para el
//! diagnóstico y el texto que ve la persona.
use super::ports::Mode;
use sealedlines_protocol::{Error, codes::CodeError, transcript::ImportError};

/// Fallo del almacén de expedientes, sea cual sea el adaptador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultError {
    Phrase,
    Exists,
    Open,
    Engine,
    Mode,
    Locked,
    Write,
    /// El borrado no se completó y puede quedar material que aún se abre.
    Wipe,
    /// El contenido quedó destruido, pero no se pudieron eliminar todos los archivos.
    WipeResidue,
}
impl VaultError {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(self) -> &'static str {
        match self {
            Self::Phrase => "VAULT_PHRASE",
            Self::Exists => "VAULT_EXISTS",
            Self::Open => "VAULT_OPEN",
            Self::Engine => "VAULT_ENGINE",
            Self::Mode => "VAULT_MODE",
            Self::Locked => "VAULT_LOCKED",
            Self::Write => "VAULT_WRITE",
            Self::Wipe => "VAULT_WIPE",
            Self::WipeResidue => "VAULT_WIPE_RESIDUE",
        }
    }
}
impl std::fmt::Display for VaultError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Phrase => "Revisa la frase y su confirmación (15 caracteres a 512 bytes)",
            Self::Exists => "El almacén ya existe. No se ha sustituido",
            Self::Open => "No se puede abrir el almacén",
            Self::Engine => "El cifrado local no está disponible",
            Self::Mode => "El almacén pertenece a otro modo",
            Self::Locked => "El almacén está abierto en otra sesión",
            Self::Write => "No se pudo guardar la operación",
            Self::Wipe => {
                "No se pudo completar el borrado. El almacén puede seguir en este equipo. Vuelve a intentarlo"
            }
            Self::WipeResidue => {
                "El almacén ya no se puede abrir, pero quedan archivos sin eliminar en la carpeta de datos. Vuelve a intentarlo o elimínalos a mano"
            }
        })
    }
}
impl std::error::Error for VaultError {}

/// Motivo por el que no se guardó o retiró la frase de coacción.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuressError {
    Current,
    Phrase,
    Same,
    Write,
}
impl std::fmt::Display for DuressError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Current => "La frase actual del almacén no es correcta",
            Self::Phrase => "Revisa la frase y su confirmación (15 caracteres a 512 bytes)",
            Self::Same => "La frase de coacción debe ser distinta de la frase del almacén",
            Self::Write => "No se pudo guardar el cambio. No se ha modificado nada",
        })
    }
}
impl std::error::Error for DuressError {}

/// Parte de un archivo de intercambio que no tiene la forma esperada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Malformed {
    /// El sobre no dice de qué tipo es.
    Format,
    /// Falta el identificador del recibo.
    Reference,
    /// La entrega firmada no viaja como texto.
    Delivery,
    /// La entrega no declara sus posiciones.
    Positions,
    /// La petición no declara una posición válida.
    Slot,
}
impl Malformed {
    fn text(self) -> &'static str {
        match self {
            Self::Format => "Formato incompatible",
            Self::Reference => "Referencia inválida",
            Self::Delivery => "Entrega inválida",
            Self::Positions => "Posiciones inválidas",
            Self::Slot => "Posición inválida",
        }
    }
}

/// Fallo de un caso de uso: el error de la capa que lo originó o una entrada inválida.
#[derive(Debug, PartialEq, Eq)]
pub enum AppError {
    Protocol(Error),
    Vault(VaultError),
    Import(ImportError),
    Codes(CodeError),
    Input,
    /// El archivo de intercambio se lee, pero le falta una parte.
    Malformed(Malformed),
    /// El archivo de intercambio es de un tipo que el modo dado no abre.
    ExchangeKind(Mode),
}
impl From<Error> for AppError {
    fn from(e: Error) -> Self {
        Self::Protocol(e)
    }
}
impl From<VaultError> for AppError {
    fn from(e: VaultError) -> Self {
        Self::Vault(e)
    }
}
impl From<ImportError> for AppError {
    fn from(e: ImportError) -> Self {
        Self::Import(e)
    }
}
impl From<CodeError> for AppError {
    fn from(e: CodeError) -> Self {
        Self::Codes(e)
    }
}
impl From<Malformed> for AppError {
    fn from(e: Malformed) -> Self {
        Self::Malformed(e)
    }
}
impl AppError {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Protocol(e) => e.code(),
            Self::Vault(e) => e.code(),
            Self::Import(e) => e.code(),
            Self::Codes(e) => e.code(),
            Self::Input => "APP_INPUT",
            Self::Malformed(_) => "UI_DOCUMENT",
            Self::ExchangeKind(_) => "UI_EXCHANGE_KIND",
        }
    }
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Protocol(e) => e.fmt(f),
            Self::Vault(e) => e.fmt(f),
            Self::Import(e) => e.fmt(f),
            Self::Codes(e) => e.fmt(f),
            Self::Input => f.write_str("Archivo incompatible o ilegible"),
            Self::Malformed(part) => f.write_str(part.text()),
            Self::ExchangeKind(Mode::Source) => {
                f.write_str("En este modo solo se abren peticiones")
            }
            Self::ExchangeKind(Mode::Viewer) => {
                f.write_str("En este modo solo se abren entregas o ampliaciones")
            }
        }
    }
}
impl std::error::Error for AppError {}
