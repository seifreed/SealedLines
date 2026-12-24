//! Errores del almacén y constancia de sus fallos.
//!
//! `VaultError`, definido con los puertos, es lo que recibe quien llama.
//! `Failure` describe lo ocurrido: cada variante se construye donde ocurre,
//! con sus campos a la vista, y de ella se obtiene el error tipado (`error`)
//! y, por separado, la constancia en el registro de diagnóstico (`record`).
//! `reported` hace ambas cosas, una vez.
//!
//! `Failure` reúne los fallos que pueden ocurrir en varios pasos con la misma
//! forma. Fuera quedan, a propósito, dos clases de constancia que anota quien
//! las produce:
//!
//! - Lo que sale bien (`vault.open`, `vault.create`, `vault.save`,
//!   `case.load`, `outbox.reserve`…): no es un fallo.
//! - Los rechazos que solo pueden darse en un sitio y llevan un evento propio
//!   con sus campos: `vault.stale_write` y `case.not_found` (`cases.rs`),
//!   `outbox.conflict`, `outbox.not_found` y `outbox.mark_failed`
//!   (`outbox.rs`), `vault.migrate_failed` (`schema.rs`),
//!   `vault.create_rollback_failed` (`create.rs`) y el `vault.engine` de
//!   abrir el archivo, que lleva el código de apertura y no el del motor
//!   (`open.rs`).
//!   Meterlos aquí sería una variante por evento, sin nada que compartir.
use super::{LOG_TARGET, Mode, VaultError};
use std::io::ErrorKind;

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
        cause: Option<sealedlines_protocol::Error>,
    },
    /// El estado guardado no corresponde a lo que el almacén dice contener.
    Integrity { step: &'static str },
    /// El estado guardado no se pudo restaurar.
    Restore { cause: sealedlines_protocol::Error },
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
    /// El almacén tiene un esquema que esta versión no admite.
    Version { mode: Mode, version: u32 },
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

impl Failure<'_> {
    /// Error tipado que corresponde al fallo. No deja constancia de nada.
    pub(crate) fn error(&self) -> VaultError {
        match self {
            Self::Write { .. } | Self::Encode { .. } => VaultError::Write,
            Self::Read { .. }
            | Self::Integrity { .. }
            | Self::Restore { .. }
            | Self::Version { .. }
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
            Self::Version { mode, version } => record_version(*mode, *version),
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

/// Fallo de una escritura del motor en `step`: lo anota una vez y entrega
/// su error. Para `map_err`.
pub(crate) fn write_failed(step: &'static str) -> impl FnOnce(rusqlite::Error) -> VaultError {
    move |cause| {
        Failure::Write {
            step,
            cause: &cause,
        }
        .reported()
    }
}

/// Fallo de una lectura del motor en `step`: lo anota una vez y entrega su
/// error. Para `map_err`.
pub(crate) fn read_failed(step: &'static str) -> impl FnOnce(rusqlite::Error) -> VaultError {
    move |cause| {
        Failure::Read {
            step,
            cause: &cause,
        }
        .reported()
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

fn record_encode(step: &'static str, cause: Option<sealedlines_protocol::Error>) {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "vault.encode_failed",
        step,
        error_code = cause.map(sealedlines_protocol::Error::code),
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
fn record_restore(cause: sealedlines_protocol::Error) {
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

/// El mismo evento que cualquier otro almacén que no se abre, con el número
/// del esquema que se encontró.
fn record_version(mode: Mode, version: u32) {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.open_rejected",
        mode = mode.name(),
        reason = "version",
        version,
        error_code = VaultError::Open.code(),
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
