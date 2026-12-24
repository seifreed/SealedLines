//! Lo que el núcleo dice a la persona, sin redactarlo: una clave estable y,
//! si hace falta, sus datos. La interfaz pone el texto del idioma activo al
//! pintar. Ninguna clave se escribe en el registro: allí va `error_code`.
//! Motivo: docs/decisions/0026-mensajes-por-clave.md.
use sealedlines_app::phrase::{PHRASE_MAX_BYTES, PHRASE_MIN_CHARS};
use sealedlines_protocol::transcript::{
    INPUT_LIMIT, LINE_LIMIT, PARTICIPANT_LIMIT, RECORD_LIMIT, Warning,
};
use serde::Serialize;

/// Bytes de un mebibyte: la unidad en la que se dice el tamaño de un archivo.
const MEBIBYTE: usize = 1024 * 1024;

/// Aviso de estado: lo que el núcleo cuenta tras una acción.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "key", content = "args", rename_all = "snake_case")]
pub enum Notice {
    /// Se ha cerrado un almacén abierto y se han descartado los borradores.
    Locked,
    /// Almacén abierto.
    VaultOpen,
    /// Expediente eliminado de este almacén.
    CaseRemoved,
    /// Exportación cancelada: no hay archivo.
    ExportCancelled,
    /// Petición denegada solo en este dispositivo.
    RequestDenied,
    /// Archivo de intercambio creado.
    FileWritten,
    /// El archivo podría haberse guardado: se puede repetir la exportación.
    FilePending,
    /// Entrega inicial comprobada; falta cotejar el recibo.
    DeliveryVerified,
    /// Ampliación comprobada contra el recibo inicial.
    GrantVerified {
        /// Posición añadida.
        position: u16,
    },
    /// La ampliación ya se había incorporado.
    AlreadyVerified,
    /// Salida en pantalla como códigos.
    CodesShown,
    /// Códigos retirados de la pantalla.
    CodesWithdrawn,
    /// Lector de códigos abierto.
    ScanStarted,
    /// Lectura cancelada.
    ScanCancelled,
    /// Envío por códigos completo.
    ScanDone,
    /// Frase de coacción guardada.
    DuressSaved,
    /// Frase de coacción retirada.
    DuressCleared,
    /// Un borrado de pánico no se completó y ninguno posterior lo ha hecho:
    /// puede quedar en el equipo lo que la persona pidió destruir.
    WipeUnfinished,
    /// Ejemplo ficticio iniciado.
    DemoStarted,
    /// El verificador del ejemplo rechazó otro recibo.
    DemoOtherReceipt,
    /// El verificador del ejemplo rechazó una copia modificada.
    DemoTampered,
    /// La fuente ficticia concedió la ampliación.
    DemoGranted {
        /// Posición añadida.
        position: u16,
    },
    /// La fuente ficticia denegó la petición.
    DemoDenied {
        /// Posición que sigue privada.
        position: u16,
    },
}

/// Motivo por el que una acción no se ha hecho, tal como se dice a la persona.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "key", content = "args", rename_all = "snake_case")]
pub enum Refusal {
    /// Falta elegir un modo.
    NoMode,
    /// La acción pertenece al otro modo.
    OtherMode,
    /// El almacén está bloqueado.
    UnlockFirst,
    /// Ya hay un almacén abierto.
    LockFirst,
    /// No hay conversación importada.
    NoImport,
    /// No hay ejemplo ficticio abierto.
    NoDemo,
    /// No hay expediente abierto.
    NoCase,
    /// No hay borrador que entregar: falta preparar y aceptar un tramo.
    NoDraft,
    /// No hay códigos en pantalla.
    NoCodes,
    /// No hay tramo en revisión.
    ReviewRange,
    /// La vista de consentimiento falta, caducó o es otra.
    ReviewSelection,
    /// El rótulo o la selección del borrador no sirven para emitir.
    ReviewDraft,
    /// Ya hay un expediente con esa etiqueta de destinatario.
    LabelTaken,
    /// La vista no es la de una petición.
    ReviewRequest,
    /// La vista no es la de una entrega.
    ReviewDelivery,
    /// La vista no corresponde a esta decisión.
    WrongPreview,
    /// El lector de códigos ya no está abierto.
    ReopenScanner,
    /// Página fuera de límites.
    PageOutOfRange,
    /// El archivo elegido no se pudo leer.
    UnreadableFile,
    /// La fuente solo abre peticiones.
    OnlyRequests,
    /// El lector solo abre entregas y ampliaciones.
    OnlyDeliveries,
    /// Falta repetir la frase al crear el almacén.
    RepeatPhrase,
    /// Falta confirmar el borrado.
    ConfirmWipe,
    /// Falta confirmar que se borra el expediente abierto.
    ConfirmDelete,
    /// No hay vigilancia de bloqueo del sistema: no se abre ningún almacén.
    MonitorUnavailable,
    /// No se pudo preparar el directorio privado.
    Directory,
    /// La frase o su confirmación no cumplen la política.
    PhrasePolicy {
        /// Longitud mínima, en caracteres.
        min_chars: usize,
        /// Tamaño máximo, en bytes.
        max_bytes: usize,
    },
    /// El ejemplo aún no tiene la ampliación.
    DemoNotGranted,
    /// El verificador del ejemplo aceptó lo que debía rechazar.
    DemoVerifier,
    /// El documento no tiene la estructura del formato.
    Format,
    /// El documento es de otra versión.
    Version,
    /// El documento supera un límite.
    Limit,
    /// Lo comprobado incumple el perfil.
    Profile,
    /// La emisión no se pudo generar.
    Internal,
    /// La firma no corresponde a la clave del expediente.
    Signature,
    /// No hay entrega inicial de ese recibo.
    UnknownReceipt,
    /// La entrega es de otro recibo u otra clave.
    ReceiptConflict,
    /// El identificador cotejado no es el del recibo.
    CompareMismatch,
    /// No hay petición pendiente que corresponda.
    RequestMismatch,
    /// La posición ya está autorizada.
    AlreadyExposed,
    /// Falta confirmar que todo el tramo quedará visible.
    ConsentRequired,
    /// La posición es relleno.
    Filler,
    /// El archivo no se pudo abrir como conversación.
    ImportInput,
    /// La conversación supera el tamaño máximo.
    ImportSize {
        /// Tamaño máximo, en mebibytes.
        max_mebibytes: usize,
    },
    /// La conversación no es texto UTF-8.
    ImportEncoding,
    /// La conversación no tiene el formato de una exportación.
    ImportHeader,
    /// La conversación tiene demasiados registros.
    ImportCount {
        /// Número máximo de registros.
        max_records: usize,
    },
    /// Los extremos no delimitan un tramo admisible.
    ImportRange {
        /// Número máximo de mensajes de un tramo.
        max_messages: usize,
    },
    /// El tramo cruza una barrera.
    ImportBarrier,
    /// El tramo reúne demasiados participantes.
    ImportParticipants {
        /// Número máximo de participantes.
        max_participants: usize,
    },
    /// La revisión ya no es la vigente.
    ImportReview,
    /// Falta el orden de las fechas.
    ImportDateOrder,
    /// No es la exportación de un chat de Telegram.
    ImportJson,
    /// No hay nada que mostrar como códigos.
    CodesEmpty,
    /// La salida no cabe en códigos.
    CodesTooLarge,
    /// El código leído no es de un intercambio.
    CodesFrame,
    /// Los códigos son de otra versión.
    CodesVersion,
    /// El código es de otro envío.
    CodesForeign,
    /// Los códigos no forman un envío íntegro.
    CodesDigest,
    /// La imagen de la cámara no se pudo leer.
    CodesImage,
    /// Ya hay un almacén: no se sustituye.
    VaultExists,
    /// El almacén no se puede abrir.
    VaultUnopenable,
    /// El cifrado local no está disponible.
    VaultEngine,
    /// El almacén es del otro modo.
    VaultMode,
    /// El almacén está abierto en otra sesión.
    VaultBusy,
    /// No se pudo guardar.
    VaultWrite,
    /// El borrado no se completó.
    VaultWipe,
    /// El borrado dejó archivos sin eliminar.
    VaultWipeResidue,
    /// La frase actual no abre el almacén.
    DuressCurrent,
    /// La frase de coacción es la del almacén.
    DuressSame,
    /// No se pudo guardar la frase de coacción.
    DuressWrite,
    /// Hay trabajo a medias de la fuente: se termina o se descarta antes de
    /// ir a otra parte.
    FinishDraft,
    /// El archivo elegido para guardar ya existe: no se sustituye.
    DestinationTaken,
}
impl Refusal {
    /// La política de frases, con los límites que aplica el núcleo.
    pub(crate) const PHRASE_POLICY: Self = Self::PhrasePolicy {
        min_chars: PHRASE_MIN_CHARS,
        max_bytes: PHRASE_MAX_BYTES,
    };
    /// Tamaño máximo de una conversación.
    pub(crate) const IMPORT_SIZE: Self = Self::ImportSize {
        max_mebibytes: INPUT_LIMIT / MEBIBYTE,
    };
    /// Número máximo de registros de una conversación.
    pub(crate) const IMPORT_COUNT: Self = Self::ImportCount {
        max_records: RECORD_LIMIT,
    };
    /// Tamaño máximo de un tramo.
    pub(crate) const IMPORT_RANGE: Self = Self::ImportRange {
        max_messages: LINE_LIMIT,
    };
    /// Número máximo de participantes de un tramo.
    pub(crate) const IMPORT_PARTICIPANTS: Self = Self::ImportParticipants {
        max_participants: PARTICIPANT_LIMIT,
    };
}

/// Advertencia del importador sobre un registro o un tramo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportWarning {
    /// El mensaje ocupa varias líneas.
    Continuation,
    /// El orden de día y mes lo indicó la persona.
    AmbiguousDate,
    /// La hora retrocede respecto al registro anterior.
    ClockBackwards,
    /// Hay más de un delimitador entre autor y cuerpo.
    Delimiters,
    /// Hay caracteres invisibles o bidireccionales.
    Invisible,
    /// Hay etiquetas de participante parecidas.
    SimilarLabels,
    /// El mensaje se editó.
    Edited,
    /// El mensaje se reenvió.
    Forwarded,
}
impl From<&Warning> for ImportWarning {
    fn from(warning: &Warning) -> Self {
        match warning {
            Warning::Continuation => Self::Continuation,
            Warning::AmbiguousDate => Self::AmbiguousDate,
            Warning::ClockBackwards => Self::ClockBackwards,
            Warning::MultipleDelimiters => Self::Delimiters,
            Warning::Invisible => Self::Invisible,
            Warning::SimilarLabels => Self::SimilarLabels,
            Warning::Edited => Self::Edited,
            Warning::Forwarded => Self::Forwarded,
        }
    }
}
