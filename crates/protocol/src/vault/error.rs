//! Errores del almacén y constancia de sus fallos.
//!
//! `VaultError` es lo que recibe quien llama. `Failure` describe lo ocurrido:
//! de él se obtiene el error tipado (`error`) y, por separado, la constancia en
//! el registro de diagnóstico (`record`). `reported` hace ambas cosas, una vez.
use super::{LOG_TARGET, Mode};
use std::io::ErrorKind;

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

/// Única evidencia admitida de un fallo de SQLite: su código de resultado.
/// El texto del error puede citar rutas o valores y nunca se registra.
pub(super) fn sql_code(error: &rusqlite::Error) -> String {
    match error {
        rusqlite::Error::QueryReturnedNoRows => "NoRows".into(),
        // Error al preparar la sentencia: se conserva el código, nunca el SQL.
        rusqlite::Error::SqlInputError { error, .. } => format!("{:?}", error.code),
        other => other
            .sqlite_error_code()
            .map_or_else(|| "Other".into(), |code| format!("{code:?}")),
    }
}

/// Evidencia de un fallo de E/S: solo su tipo, nunca la ruta.
pub(super) fn io_code(error: &std::io::Error) -> String {
    format!("{:?}", error.kind())
}

/// Lo que el almacén vio fallar, con la evidencia que admite el registro.
pub(crate) enum Failure<'a> {
    /// Escritura rechazada por el motor.
    Write {
        step: &'static str,
        cause: &'a rusqlite::Error,
    },
    /// Lectura fallida.
    Read {
        step: &'static str,
        cause: &'a rusqlite::Error,
    },
    /// El estado del caso no pudo prepararse para guardarlo: defecto interno.
    Encode {
        step: &'static str,
        cause: Option<crate::Error>,
    },
    /// El estado guardado no corresponde a lo que el almacén dice contener.
    Integrity { step: &'static str },
    /// El estado guardado no se pudo restaurar.
    Restore { cause: crate::Error },
    /// El almacén no se ha creado.
    Create {
        mode: Mode,
        error: VaultError,
        kind: Option<ErrorKind>,
    },
    /// El almacén no se ha abierto.
    Open {
        mode: Mode,
        reason: &'static str,
        error: VaultError,
        evidence: Option<String>,
    },
    /// Primera lectura cifrada fallida.
    Key { mode: Mode, evidence: &'a str },
    /// El motor de cifrado no responde como se espera.
    Engine {
        step: &'static str,
        cause: Option<&'a rusqlite::Error>,
    },
    /// No se pudo tomar el bloqueo de sesión.
    Lock {
        reason: &'static str,
        error: VaultError,
        evidence: Option<String>,
    },
    /// La carpeta del almacén no es privada o no es accesible.
    Parent {
        reason: &'static str,
        kind: Option<ErrorKind>,
    },
}

impl<'a> Failure<'a> {
    pub(super) fn write(step: &'static str, cause: &'a rusqlite::Error) -> Self {
        Self::Write { step, cause }
    }
    pub(super) fn read(step: &'static str, cause: &'a rusqlite::Error) -> Self {
        Self::Read { step, cause }
    }
    pub(super) fn encode(step: &'static str, cause: Option<crate::Error>) -> Self {
        Self::Encode { step, cause }
    }
    pub(super) fn integrity(step: &'static str) -> Self {
        Self::Integrity { step }
    }
    pub(super) fn restore(cause: crate::Error) -> Self {
        Self::Restore { cause }
    }
    pub(super) fn create(mode: Mode, error: VaultError, kind: Option<ErrorKind>) -> Self {
        Self::Create { mode, error, kind }
    }
    pub(super) fn open(
        mode: Mode,
        reason: &'static str,
        error: VaultError,
        evidence: Option<String>,
    ) -> Self {
        Self::Open {
            mode,
            reason,
            error,
            evidence,
        }
    }
    pub(crate) fn key(mode: Mode, evidence: &'a str) -> Self {
        Self::Key { mode, evidence }
    }
    pub(super) fn engine(step: &'static str, cause: Option<&'a rusqlite::Error>) -> Self {
        Self::Engine { step, cause }
    }
    pub(super) fn lock(reason: &'static str, error: VaultError, evidence: Option<String>) -> Self {
        Self::Lock {
            reason,
            error,
            evidence,
        }
    }
    pub(super) fn parent(reason: &'static str, kind: Option<ErrorKind>) -> Self {
        Self::Parent { reason, kind }
    }

    /// Error tipado que corresponde al fallo. No deja constancia de nada.
    pub(crate) fn error(&self) -> VaultError {
        match self {
            Self::Write { .. } | Self::Encode { .. } => VaultError::Write,
            Self::Read { .. }
            | Self::Integrity { .. }
            | Self::Restore { .. }
            | Self::Key { .. }
            | Self::Parent { .. } => VaultError::Open,
            Self::Engine { .. } => VaultError::Engine,
            Self::Create { error, .. } | Self::Open { error, .. } | Self::Lock { error, .. } => {
                *error
            }
        }
    }

    /// Deja constancia del fallo en el registro de diagnóstico. No construye el error.
    pub(crate) fn record(&self) {
        match self {
            Self::Write { step, cause } => record_write(step, cause),
            Self::Read { step, cause } => record_read(step, cause),
            Self::Encode { step, cause } => record_encode(step, *cause),
            Self::Integrity { step } => record_integrity(step),
            Self::Restore { cause } => record_restore(*cause),
            Self::Create { mode, error, kind } => record_create(*mode, *error, *kind),
            Self::Open {
                mode,
                reason,
                error,
                evidence,
            } => record_open(*mode, reason, *error, evidence.as_deref()),
            Self::Key { mode, evidence } => record_key(*mode, evidence),
            Self::Engine { step, cause } => record_engine(step, *cause),
            Self::Lock {
                reason,
                error,
                evidence,
            } => record_lock(reason, *error, evidence.as_deref()),
            Self::Parent { reason, kind } => record_parent(reason, *kind),
        }
    }

    /// Deja constancia una sola vez del fallo y entrega su error tipado.
    pub(crate) fn reported(self) -> VaultError {
        self.record();
        self.error()
    }
}

/// Una restricción incumplida es un rechazo previsto; el resto indica un defecto
/// o un problema del soporte (disco lleno, E/S, corrupción).
fn record_write(step: &'static str, cause: &rusqlite::Error) {
    let code = sql_code(cause);
    if cause.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "vault.write_failed",
            step,
            error_code = VaultError::Write.code(),
            error_type = code.as_str(),
            "El almacén rechazó la escritura por una restricción"
        );
    } else {
        tracing::error!(
            target: LOG_TARGET,
            event_name = "vault.write_failed",
            step,
            error_code = VaultError::Write.code(),
            error_type = code.as_str(),
            "Fallo de escritura en el almacén"
        );
    }
}

fn record_read(step: &'static str, cause: &rusqlite::Error) {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "vault.read_failed",
        step,
        error_code = VaultError::Open.code(),
        error_type = sql_code(cause).as_str(),
        "Fallo de lectura en el almacén"
    );
}

fn record_encode(step: &'static str, cause: Option<crate::Error>) {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "vault.encode_failed",
        step,
        error_code = cause.map(crate::Error::code),
        "No se pudo preparar el estado del caso para guardarlo"
    );
}

fn record_integrity(step: &'static str) {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "vault.integrity_failure",
        step,
        "El estado guardado del caso no supera la comprobación de integridad"
    );
}

/// Quien restaura ya dejó el error con el paso exacto (`case.restore_failed`);
/// aquí solo consta que el almacén lo vio, para no contar dos errores por un
/// mismo fallo.
fn record_restore(cause: crate::Error) {
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "vault.integrity_failure",
        step = "restore",
        error_code = cause.code(),
        "El estado guardado del caso no se pudo restaurar"
    );
}

fn record_create(mode: Mode, error: VaultError, kind: Option<ErrorKind>) {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.create_rejected",
        mode = mode.name(),
        error_code = error.code(),
        error_type = kind.map(tracing::field::debug),
        "No se ha creado el almacén"
    );
}

fn record_open(mode: Mode, reason: &'static str, error: VaultError, evidence: Option<&str>) {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.open_rejected",
        mode = mode.name(),
        reason,
        error_code = error.code(),
        error_type = evidence,
        "No se ha abierto el almacén"
    );
}

/// La misma constancia sirve para una frase incorrecta y para cualquier otro
/// motivo por el que el almacén no se abre.
fn record_key(mode: Mode, evidence: &str) {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.key_rejected",
        mode = mode.name(),
        error_code = VaultError::Open.code(),
        error_type = evidence,
        "Frase incorrecta o almacén ilegible"
    );
}

fn record_engine(step: &'static str, cause: Option<&rusqlite::Error>) {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "vault.engine",
        step,
        error_code = VaultError::Engine.code(),
        error_type = cause.map(sql_code).as_deref(),
        "El motor de cifrado local no responde como se espera"
    );
}

fn record_lock(reason: &'static str, error: VaultError, evidence: Option<&str>) {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.lock_contention",
        reason,
        error_code = error.code(),
        error_type = evidence,
        "No se pudo tomar el bloqueo de sesión del almacén"
    );
}

fn record_parent(reason: &'static str, kind: Option<ErrorKind>) {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.parent_insecure",
        reason,
        error_code = VaultError::Open.code(),
        error_type = kind.map(tracing::field::debug),
        "La carpeta del almacén no es privada o no es accesible"
    );
}
