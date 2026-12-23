//! Acceso reservado al usuario: permisos en Unix y lista de control en Windows.
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub(crate) use unix::{is_private, owner_only};
#[cfg(windows)]
pub(crate) use windows::restrict;

use std::path::Path;

/// Los eventos de los submódulos salen con el componente del módulo padre.
const LOG_TARGET: &str = module_path!();

/// Paso que impidió dejar privado un archivo o una carpeta. Nunca lleva la ruta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrivacyError {
    /// La carpeta no se pudo crear.
    Create { kind: std::io::ErrorKind },
    /// Los permisos de la carpeta no se pudieron cambiar.
    #[cfg(unix)]
    Permissions { kind: std::io::ErrorKind },
    /// Una API de Windows impidió restringir el acceso.
    #[cfg(windows)]
    Restrict { step: &'static str },
}

/// Solo el paso y el tipo de error de E/S: la ruta nunca se registra.
fn directory_failed(step: &'static str, kind: std::io::ErrorKind) {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "privacy.directory_failed",
        step,
        error_type = ?kind,
        "No se pudo preparar la carpeta privada"
    );
}

/// Crea la carpeta si falta y la deja accesible solo para el usuario.
pub(crate) fn private_directory(path: &Path) -> Result<(), PrivacyError> {
    std::fs::create_dir_all(path).map_err(|error| {
        directory_failed("create", error.kind());
        PrivacyError::Create { kind: error.kind() }
    })?;
    #[cfg(unix)]
    unix::restrict_directory(path).map_err(|error| {
        directory_failed("permissions", error.kind());
        PrivacyError::Permissions { kind: error.kind() }
    })?;
    #[cfg(windows)]
    restrict(path)?;
    Ok(())
}

/// Firma que usa el controlador mientras no adopte `private_directory`.
pub(crate) fn directory(path: &Path) -> Result<(), ()> {
    private_directory(path).map_err(drop)
}
