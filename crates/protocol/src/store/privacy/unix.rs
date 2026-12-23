//! Permisos de Unix: solo el propietario lee y escribe.
use std::{
    fs::{Metadata, OpenOptions, Permissions},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
};

/// Archivo que solo su propietario lee y escribe.
const OWNER_FILE_MODE: u32 = 0o600;
/// Carpeta que solo su propietario recorre y modifica.
const OWNER_DIRECTORY_MODE: u32 = 0o700;
/// Bits de permiso del grupo y del resto de usuarios.
const OTHERS_MASK: u32 = 0o077;

/// Hace que el archivo que se cree nazca reservado a su propietario.
pub(crate) fn owner_only(options: &mut OpenOptions) {
    options.mode(OWNER_FILE_MODE);
}

/// Nadie más que el propietario tiene permisos sobre el archivo o la carpeta.
pub(crate) fn is_private(metadata: &Metadata) -> bool {
    metadata.permissions().mode() & OTHERS_MASK == 0
}

pub(super) fn restrict_directory(path: &Path) -> std::io::Result<()> {
    std::fs::set_permissions(path, Permissions::from_mode(OWNER_DIRECTORY_MODE))
}
