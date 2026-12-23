//! Revisión de una conversación importada: registros, avisos y fuente.
use sealedlines_protocol::{
    TEXT_LIMIT,
    transcript::{
        DateOrder as CoreDateOrder, Fragment, ImportSession, Profile as CoreProfile, Record,
        Warning, fragments,
    },
};
use serde::Serialize;

/// Fuente detectada por el importador.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    /// WhatsApp en Android.
    Android,
    /// WhatsApp en iOS.
    Ios,
    /// Telegram Desktop.
    Telegram,
}
impl From<CoreProfile> for Profile {
    fn from(profile: CoreProfile) -> Self {
        match profile {
            CoreProfile::Android => Self::Android,
            CoreProfile::Ios => Self::Ios,
            CoreProfile::Telegram => Self::Telegram,
        }
    }
}

/// Orden de los campos de fecha en las cabeceras del archivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DateOrder {
    /// Día y después mes.
    DayMonth,
    /// Mes y después día.
    MonthDay,
    /// Año primero.
    YearFirst,
}
impl From<CoreDateOrder> for DateOrder {
    fn from(order: CoreDateOrder) -> Self {
        match order {
            CoreDateOrder::DayMonth => Self::DayMonth,
            CoreDateOrder::MonthDay => Self::MonthDay,
            CoreDateOrder::YearFirst => Self::YearFirst,
        }
    }
}

/// Registros entre los que cabe un tramo: los que el núcleo admite como
/// primero y como último.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct RangeBounds {
    /// Primer registro que puede abrir un tramo.
    pub first: usize,
    /// Último registro que puede cerrarlo.
    pub last: usize,
}
impl RangeBounds {
    /// Los extremos que la revisión de un tramo aceptaría en `import`.
    pub(crate) fn of(import: &ImportSession) -> Self {
        let (first, last) = import.range_bounds();
        Self { first, last }
    }
}

/// Trozo de un texto con los caracteres invisibles ya señalados.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Segment {
    /// Texto que se ve tal cual.
    Text(String),
    /// Código Unicode de un carácter invisible, como `U+200B`.
    Code(String),
}
impl From<Fragment> for Segment {
    fn from(fragment: Fragment) -> Self {
        match fragment {
            Fragment::Visible(text) => Self::Text(text),
            Fragment::Invisible(character) => Self::Code(format!("U+{:04X}", u32::from(character))),
        }
    }
}

/// Un registro de la conversación importada en la pantalla de revisión.
#[derive(Clone, Serialize)]
pub struct ReviewRow {
    /// Número del registro, desde 1.
    pub record: usize,
    /// Primera línea del archivo que ocupa.
    pub first_line: usize,
    /// Última línea del archivo que ocupa.
    pub last_line: usize,
    /// Cabecera tal como está en el archivo.
    pub header: String,
    /// Nombre del participante, si lo hay.
    pub label: Option<String>,
    /// Texto, recortado si es largo.
    pub text: String,
    /// No puede entrar en un tramo.
    pub barrier: bool,
    /// Avisos del registro.
    pub warnings: Vec<String>,
    /// El texto se ha recortado para enseñarlo.
    pub truncated: bool,
    /// Primera y última línea del archivo que ocupa el registro; nulo si la
    /// fuente no tiene líneas que citar.
    pub lines: Option<(usize, usize)>,
    /// El texto lleva caracteres invisibles o bidireccionales.
    pub invisible: bool,
    /// El texto de `text` con cada carácter invisible sustituido por su
    /// código; nulo si el registro no lleva el aviso.
    pub marked: Option<Vec<Segment>>,
}
impl ReviewRow {
    /// Fila de revisión del registro `index` (desde 0), con el texto acotado.
    pub(crate) fn of(index: usize, record: &Record, profile: CoreProfile) -> Self {
        let text: String = record.text.chars().take(TEXT_LIMIT).collect();
        let invisible = record.warnings.contains(&Warning::Invisible);
        Self {
            record: index + 1,
            first_line: record.first_line,
            last_line: record.last_line,
            header: record.header.clone(),
            label: record.label.clone(),
            marked: invisible.then(|| fragments(&text).into_iter().map(Segment::from).collect()),
            text,
            truncated: record.text.chars().nth(TEXT_LIMIT).is_some(),
            barrier: record.is_barrier(),
            warnings: record.warnings.iter().map(warning).collect(),
            lines: profile
                .cites_lines()
                .then_some((record.first_line, record.last_line)),
            invisible,
        }
    }
}

/// Texto visible de un aviso del importador.
pub(crate) fn warning(w: &Warning) -> String {
    match w {
        Warning::Continuation => "Mensaje con continuaciones: revisa sus límites",
        Warning::AmbiguousDate => "Fecha ambigua: el orden de día y mes lo has indicado tú",
        Warning::ClockBackwards => "La hora retrocede: se conserva el orden del TXT",
        Warning::MultipleDelimiters => "Varios delimitadores: confirma dónde comienza el cuerpo",
        Warning::Invisible => "Hay caracteres invisibles o bidireccionales",
        Warning::SimilarLabels => "Hay etiquetas parecidas: no se fusionan participantes",
        Warning::Edited => "Mensaje editado: se conserva el texto exportado, con su marca",
        Warning::Forwarded => "Mensaje reenviado: el alias es de quien lo reenvió",
    }
    .into()
}
