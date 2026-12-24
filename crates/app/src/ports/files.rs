//! Archivos que la persona elige: leerlos acotados y escribirlos sin
//! sustituir nada.
use std::path::Path;

/// Paso en el que se rechazó la lectura de un archivo de entrada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadStep {
    /// Abrir el archivo.
    Open,
    /// Consultar sus metadatos.
    Metadata,
    /// No es un archivo regular.
    NotRegular,
    /// Leer su contenido.
    Read,
    /// Supera el límite pedido.
    Limit,
}
impl ReadStep {
    /// Palabra fija del paso para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Metadata => "metadata",
            Self::NotRegular => "not_regular",
            Self::Read => "read",
            Self::Limit => "limit",
        }
    }
}
/// Lectura rechazada: el paso y, si lo hubo, el tipo de error de E/S. Nunca
/// lleva la ruta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadFailure {
    /// Paso en el que se rechazó.
    pub step: ReadStep,
    /// Tipo de error de E/S, si lo hubo.
    pub kind: Option<std::io::ErrorKind>,
}

/// Paso en el que falló la escritura de un archivo de intercambio. Son los
/// pasos de la promesa del puerto, no los de quien la cumple: cómo se
/// consigue cada uno es cosa del adaptador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteStep {
    /// Preparar el destino para recibir el archivo.
    Prepare,
    /// Escribir los bytes.
    Write,
    /// Dar al archivo su nombre, sin sustituir otro.
    Publish,
    /// Confirmar que lo escrito ya no depende de la memoria.
    Confirm,
}
impl WriteStep {
    /// Palabra fija del paso para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::Prepare => "prepare",
            Self::Write => "write",
            Self::Publish => "publish",
            Self::Confirm => "confirm",
        }
    }
}
/// Escritura fallida: el paso y el tipo de error de E/S. Nunca lleva la ruta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteFailure {
    /// Paso en el que falló.
    pub step: WriteStep,
    /// Tipo de error de E/S.
    pub kind: std::io::ErrorKind,
}

/// Archivos que la persona elige para intercambiar con el otro equipo.
pub trait ExchangeFiles {
    /// Lee un archivo regular de `limit` bytes como mucho, sin seguir enlaces.
    fn read(&self, path: &Path, limit: usize) -> Result<Vec<u8>, ReadFailure>;
    /// Escribe un archivo nuevo y lo confirma. Nunca sustituye uno
    /// existente: en ese caso falla en [`WriteStep::Publish`] con
    /// [`std::io::ErrorKind::AlreadyExists`].
    fn write_new(&self, path: &Path, bytes: &[u8]) -> Result<(), WriteFailure>;
    /// Ese nombre ya está ocupado, por lo que sea: [`Self::write_new`] lo
    /// rechazaría. Sirve para decirlo antes de comprometer nada; quien
    /// decide sigue siendo la escritura, así que lo que no se puede
    /// comprobar no cuenta como ocupado.
    fn is_taken(&self, path: &Path) -> bool;
}
