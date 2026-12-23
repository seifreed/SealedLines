//! Por qué no se acepta una conversación o un tramo: el error que ve la
//! persona y la comprobación exacta que queda en el registro.

/// Motivo por el que una conversación exportada o un tramo no se aceptan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// El archivo no se pudo abrir o no es de una clase admitida.
    Input,
    /// Supera el tamaño máximo.
    Size,
    /// No es texto UTF-8 legible.
    Encoding,
    /// No tiene el formato de una conversación exportada.
    Header,
    /// Tiene demasiados registros.
    Count,
    /// Los extremos no delimitan un tramo admisible.
    Range,
    /// El tramo cruza un registro que no puede entrar en él.
    Barrier,
    /// El tramo reúne demasiados participantes.
    Participants,
    /// La revisión ya no es la vigente o le falta una confirmación.
    Review,
    /// Falta saber el orden de las fechas, o ya lo fija el archivo.
    DateOrder,
    /// No es la exportación de un chat de Telegram.
    Json,
}
impl ImportError {
    /// Código estable del fallo para el diagnóstico y la interfaz.
    pub fn code(self) -> &'static str {
        match self {
            Self::Input => "IMP_INPUT",
            Self::Size => "IMP_SIZE",
            Self::Encoding => "IMP_ENCODING",
            Self::Header => "IMP_HEADER",
            Self::Count => "IMP_COUNT",
            Self::Range => "IMP_RANGE",
            Self::Barrier => "IMP_BARRIER",
            Self::Participants => "IMP_PARTICIPANTS",
            Self::Review => "IMP_REVIEW",
            Self::DateOrder => "IMP_DATE_ORDER",
            Self::Json => "IMP_JSON",
        }
    }
    /// Frase fija en castellano para la interfaz. No cita el archivo.
    pub fn message(self) -> &'static str {
        match self {
            Self::Input => "No se ha podido abrir ese archivo. Elige un archivo de conversación",
            Self::Size => "El archivo supera el tamaño máximo de 10 MiB. No se ha leído una parte",
            Self::Encoding => "El archivo no es texto UTF-8 legible",
            Self::Header => "El archivo no tiene el formato de una conversación exportada",
            Self::Count => "El archivo tiene más de 50 000 registros",
            Self::Range => "Elige un tramo continuo de 1 a 256 mensajes dentro del archivo",
            Self::Barrier => {
                "El tramo cruza un evento, un adjunto o un mensaje no apto. Elige otros extremos"
            }
            Self::Participants => "El tramo tiene más de 26 participantes. Elige uno menor",
            Self::Review => "La revisión ha cambiado. Vuelve a revisar el tramo",
            Self::DateOrder => {
                "Indica antes si las fechas del archivo empiezan por el día o el mes"
            }
            Self::Json => "El archivo no es la exportación de un chat de Telegram",
        }
    }
}
impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}
impl std::error::Error for ImportError {}

/// Comprobación que falló al leer un archivo. Cada una fija el error que ve
/// la persona y el motivo que queda en el registro, sin citar el contenido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rejection {
    /// Archivo demasiado grande.
    Size,
    /// No es UTF-8.
    Encoding,
    /// Contiene un carácter nulo.
    Nul,
    /// Contiene un retorno de carro suelto.
    CarriageReturn,
    /// Contiene caracteres de control.
    Control,
    /// Una fecha no existe en el calendario.
    Date,
    /// Mezcla cabeceras de Android y de iOS.
    MixedProfiles,
    /// Una cabecera no tiene la forma esperada.
    Header,
    /// Hay texto antes de la primera cabecera.
    OrphanLine,
    /// No hay ninguna cabecera.
    NoHeader,
    /// Las cabeceras no comparten un orden de fecha.
    DateOrder,
    /// Demasiados registros.
    Count,
    /// JSON anidado en exceso.
    Depth,
    /// No es JSON válido.
    Json,
    /// Es la exportación de toda la cuenta, no de un chat.
    AccountExport,
    /// No es un chat.
    NotChat,
    /// El chat no tiene mensajes.
    NoMessages,
}
impl Rejection {
    /// Error que ve la persona.
    pub(super) fn error(self) -> ImportError {
        match self {
            Self::Size => ImportError::Size,
            Self::Encoding | Self::Nul | Self::CarriageReturn | Self::Control => {
                ImportError::Encoding
            }
            Self::Date
            | Self::MixedProfiles
            | Self::Header
            | Self::OrphanLine
            | Self::NoHeader
            | Self::DateOrder => ImportError::Header,
            Self::Count => ImportError::Count,
            Self::Depth | Self::Json | Self::AccountExport | Self::NotChat | Self::NoMessages => {
                ImportError::Json
            }
        }
    }
    /// Nombre fijo de la comprobación para el campo `reason` del registro.
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::Size => "size",
            Self::Encoding => "encoding",
            Self::Nul => "nul",
            Self::CarriageReturn => "carriage_return",
            Self::Control => "control",
            Self::Date => "date",
            Self::MixedProfiles => "mixed_profiles",
            Self::Header => "header",
            Self::OrphanLine => "orphan_line",
            Self::NoHeader | Self::NoMessages => "empty",
            Self::DateOrder => "date_order",
            Self::Count => "count",
            Self::Depth => "depth",
            Self::Json => "json",
            Self::AccountExport => "account_export",
            Self::NotChat => "not_chat",
        }
    }
}
