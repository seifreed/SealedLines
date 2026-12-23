//! Errores de la aplicación y de sus puertos: un código estable para el
//! diagnóstico y el texto que ve la persona.
use super::{phrase, ports::Mode};
use sealedlines_protocol::{Error, codes::CodeError, transcript::ImportError};

/// Fallo del almacén de expedientes, sea cual sea el adaptador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultError {
    /// La frase o su confirmación no cumplen la política.
    Phrase,
    /// Ya hay un almacén: no se sustituye.
    Exists,
    /// El almacén, o lo que se le pide, no se puede abrir o leer.
    Open,
    /// El motor de cifrado no está disponible.
    Engine,
    /// El almacén pertenece al otro modo.
    Mode,
    /// Otra sesión lo tiene abierto.
    Locked,
    /// No se pudo guardar.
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
            Self::Phrase => return phrase::write_policy(f),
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
    /// La frase actual no abre el almacén.
    Current,
    /// La frase de coacción o su confirmación no cumplen la política.
    Phrase,
    /// La frase de coacción es la misma que la del almacén.
    Same,
    /// No se pudo guardar el cambio.
    Write,
}
impl DuressError {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(self) -> &'static str {
        match self {
            Self::Current => "DURESS_CURRENT",
            Self::Phrase => "DURESS_PHRASE",
            Self::Same => "DURESS_SAME",
            Self::Write => "DURESS_WRITE",
        }
    }
}
impl std::fmt::Display for DuressError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Current => "La frase actual del almacén no es correcta",
            Self::Phrase => return phrase::write_policy(f),
            Self::Same => "La frase de coacción debe ser distinta de la frase del almacén",
            Self::Write => "No se pudo guardar el cambio. No se ha modificado nada",
        })
    }
}
impl std::error::Error for DuressError {}

/// Confirmación expresa que una acción irreversible exige a la persona.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirmation {
    /// Repetir la frase al crear un almacén.
    NewPhrase,
    /// Confirmar el borrado de un expediente.
    DeleteCase,
    /// Confirmar el borrado de pánico.
    Wipe,
}

/// Código estable de una acción irreversible a la que le falta la
/// confirmación expresa de la persona.
pub const CONFIRMATION_CODE: &str = "UI_CONFIRMATION";

/// Código estable de una entrada que no se pudo leer.
pub const INPUT_CODE: &str = "APP_INPUT";

/// Fallo de un caso de uso: el error de la capa que lo originó o una regla
/// de la aplicación que no se cumple. El código y el texto de las reglas
/// propias los pone la presentación.
#[derive(Debug, PartialEq, Eq)]
pub enum AppError {
    /// Rechazo del dominio.
    Protocol(Error),
    /// Fallo del almacén.
    Vault(VaultError),
    /// Conversación exportada que no se acepta.
    Import(ImportError),
    /// Envío por códigos que no se puede preparar o leer.
    Codes(CodeError),
    /// El archivo elegido no se pudo leer.
    Input,
    /// El archivo de intercambio es de un tipo que el modo dado no abre.
    ExchangeKind(Mode),
    /// Falta una confirmación expresa de la persona.
    Unconfirmed(Confirmation),
    /// Ya hay un expediente para un destinatario con esa etiqueta: cada
    /// uno lleva la suya.
    LabelTaken,
    /// No hay conversación importada con la que trabajar.
    NoImport,
    /// No hay tramo en revisión que aceptar.
    NoRange,
    /// No hay borrador aceptado del que entregar nada.
    NoDraft,
    /// La página pedida queda fuera de lo que se puede numerar.
    PageOutOfRange,
    /// La acción necesita un modo elegido.
    ModeRequired,
    /// La carpeta privada de los almacenes no se pudo preparar.
    Directory,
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
