//! Adaptadores del sistema: almacén cifrado, coacción y borrado, privacidad
//! de archivos. Es la única capa que toca el disco y el motor SQLCipher.
pub(crate) mod duress;
pub(crate) mod privacy;
pub mod vault;
