//! Registros de una conversación importada: de dónde viene, en qué orden
//! están sus fechas y qué hay que avisar de cada mensaje.
use super::{calendar, markers};
use crate::limits::TEXT_LIMIT;

/// Aplicación y plataforma que exportó la conversación.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// «Exportar chat» de WhatsApp en Android.
    Android,
    /// «Exportar chat» de WhatsApp en iOS.
    Ios,
    /// `result.json` de Telegram Desktop.
    Telegram,
}
impl Profile {
    /// Nombre fijo para diagnóstico y para la interfaz.
    pub fn token(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Ios => "ios",
            Self::Telegram => "telegram",
        }
    }
    /// Si los registros citan líneas del archivo: un TXT las tiene; el JSON
    /// de Telegram numera mensajes, no líneas.
    pub fn cites_lines(self) -> bool {
        match self {
            Self::Android | Self::Ios => true,
            Self::Telegram => false,
        }
    }
}
/// Orden de los campos de fecha en las cabeceras de un TXT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateOrder {
    /// Día y después mes.
    DayMonth,
    /// Mes y después día.
    MonthDay,
    /// Año primero: no es ambiguo.
    YearFirst,
}
impl DateOrder {
    /// Palabra fija para el diagnóstico.
    pub fn token(self) -> &'static str {
        match self {
            Self::DayMonth => "day_month",
            Self::MonthDay => "month_day",
            Self::YearFirst => "year_first",
        }
    }
}
/// Aviso de revisión de un tramo que la persona debe aceptar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// El mensaje ocupa varias líneas del archivo.
    Continuation,
    /// Su fecha vale con los dos órdenes posibles.
    AmbiguousDate,
    /// Su hora es anterior a la del mensaje previo.
    ClockBackwards,
    /// La cabecera contiene más de un separador de nombre.
    MultipleDelimiters,
    /// Contiene caracteres invisibles.
    Invisible,
    /// Dos etiquetas del tramo se leen igual.
    SimilarLabels,
    /// La aplicación lo marca como editado.
    Edited,
    /// La aplicación lo marca como reenviado.
    Forwarded,
}

/// Un mensaje de la conversación importada, con sus líneas de origen.
pub struct Record {
    /// Primera línea del archivo que ocupa, desde 1.
    pub first_line: usize,
    /// Última línea del archivo que ocupa.
    pub last_line: usize,
    /// Cabecera tal como está en el archivo.
    pub header: String,
    /// Nombre del participante; un evento del sistema no tiene.
    pub label: Option<String>,
    /// Cuerpo del mensaje.
    pub text: String,
    /// Avisos de revisión del registro.
    pub warnings: Vec<Warning>,
    /// No puede entrar en ningún tramo aunque tenga autor y texto: lo marcó
    /// la persona, o quien lo leyó vio en él un aviso de la aplicación (iOS)
    /// o un contenido que no es solo texto (Telegram).
    pub(super) barred: bool,
    /// Identidad estable de la fuente, si la hay, para no fusionar homónimos.
    pub(super) identity: Option<String>,
    /// Fecha y hora de la cabecera, si es un TXT.
    pub(super) stamp: Option<calendar::Stamp>,
}
impl Record {
    /// Si este registro no puede entrar en un tramo y lo corta.
    pub fn is_barrier(&self) -> bool {
        self.barred
            || self.label.is_none()
            || self.text.trim().is_empty()
            || self.text.len() > TEXT_LIMIT
            || markers::is_barrier(&self.text)
    }
}
