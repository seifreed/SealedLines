//! Acciones que la interfaz puede pedir. `Action` es el contrato de entrada IPC.
use sealedlines_app::Mode;
use serde::{Deserialize, Serialize};

/// Modo de la aplicación elegido por la persona.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DesktopMode {
    /// Quien emite.
    Source,
    /// Quien comprueba.
    Viewer,
}
impl DesktopMode {
    /// El modo tal como lo conoce la aplicación.
    pub(super) fn core(self) -> Mode {
        match self {
            Self::Source => Mode::Source,
            Self::Viewer => Mode::Viewer,
        }
    }
}

/// Alcance del borrado de pánico: el almacén del modo elegido o los dos.
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WipeScope {
    /// Solo el almacén del modo elegido.
    Current,
    /// Los almacenes de los dos modos.
    All,
}
impl WipeScope {
    /// El alcance tal como lo conoce la aplicación.
    pub(super) fn core(self) -> sealedlines_app::session::WipeScope {
        match self {
            Self::Current => sealedlines_app::session::WipeScope::Current,
            Self::All => sealedlines_app::session::WipeScope::All,
        }
    }
}

/// Lo que la interfaz puede pedir al núcleo. Es una lista cerrada.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// Sondeo periódico: devuelve la proyección sin cambiar nada.
    Status {},
    /// La persona ha hecho algo en la ventana: aplaza el bloqueo.
    Interact {},
    /// Volver a la pantalla de inicio, cerrando lo abierto.
    Home {},
    /// Bloquear el almacén abierto.
    Lock {},
    /// Elegir el modo de trabajo.
    SelectMode {
        /// Modo elegido.
        mode: DesktopMode,
    },
    /// Abrir el almacén del modo elegido o, si no existe, crearlo.
    Unlock {
        /// Frase del almacén.
        phrase: String,
        /// La frase repetida; solo hace falta para crear.
        confirmation: Option<String>,
    },
    /// Enseñar una página de la lista de expedientes.
    List {
        /// Página, desde 0.
        page: usize,
    },
    /// Abrir un expediente de la lista.
    OpenCase {
        /// Identificador de su recibo.
        id: String,
    },
    /// Elegir una conversación exportada e importarla.
    Import {},
    /// Enseñar una página de la conversación importada.
    ReviewPage {
        /// Página, desde 0.
        page: usize,
        /// Texto buscado; vacío para verlo todo.
        query: String,
    },
    /// Marcar un registro como barrera que ningún tramo cruza.
    MarkBarrier {
        /// Número del registro, desde 1.
        record: usize,
    },
    /// Indicar el orden de las fechas cuando el archivo no lo demuestra.
    SetDateOrder {
        /// El día va antes que el mes.
        day_first: bool,
    },
    /// Preparar la revisión de un tramo.
    PrepareRange {
        /// Primer registro del tramo, desde 1.
        start: usize,
        /// Último registro del tramo.
        end: usize,
    },
    /// Aceptar el tramo revisado como borrador.
    AcceptRange {
        /// Confirma los extremos.
        boundaries: bool,
        /// Confirma los participantes.
        participants: bool,
        /// Confirma haber leído los avisos.
        warnings: bool,
    },
    /// Ver lo que recibiría el destinatario de una entrega inicial.
    PreviewInitial {
        /// Etiqueta local del destinatario.
        label: String,
        /// Posiciones que se entregarían.
        slots: Vec<u16>,
    },
    /// Emitir la entrega inicial revisada o repetir una salida reservada.
    Commit {
        /// Vista de consentimiento que se revisó.
        preview_id: String,
        /// Confirma que todo el tramo quedará visible.
        confirm_all: bool,
        /// Mostrar la salida como códigos en lugar de guardar un archivo.
        #[serde(default)]
        codes: bool,
    },
    /// Elegir un archivo de intercambio y abrirlo.
    ChooseExchange {},
    /// Retirar los códigos de la pantalla.
    CodesDone {},
    /// Abrir el lector de códigos.
    ScanStart {},
    /// Una imagen de la cámara para el lector de códigos.
    ScanFrame {
        /// Ancho, en píxeles.
        width: usize,
        /// Alto, en píxeles.
        height: usize,
        /// Luminancia por filas, un byte por píxel, en base64.
        luma: String,
    },
    /// Cerrar el lector de códigos.
    ScanCancel {},
    /// Incorporar la entrega revisada.
    AcceptDelivery {
        /// Vista de consentimiento que se revisó.
        preview_id: String,
    },
    /// Decidir sobre una petición revisada.
    Decide {
        /// Vista de consentimiento que se revisó.
        preview_id: String,
        /// Conceder (`true`) o denegar.
        approve: bool,
        /// Confirma que todo el tramo quedará visible.
        confirm_all: bool,
        /// Mostrar la ampliación como códigos en lugar de guardar un archivo.
        #[serde(default)]
        codes: bool,
    },
    /// Pedir una posición privada del expediente abierto.
    Request {
        /// Posición pedida.
        position: u16,
        /// Mostrar la petición como códigos en lugar de guardar un archivo.
        #[serde(default)]
        codes: bool,
    },
    /// Cotejar el recibo con el identificador que dicta la fuente.
    Compare {
        /// Identificador dictado.
        id: String,
    },
    /// Cancelar la petición pendiente de una posición.
    CancelRequest {
        /// Posición de la petición.
        position: u16,
    },
    /// Reactivar la petición cancelada de una posición.
    ReactivateRequest {
        /// Posición de la petición.
        position: u16,
    },
    /// Volver a enseñar una salida reservada para exportarla otra vez.
    Retry {
        /// Nombre de la salida, tal como lo lista el expediente.
        operation: String,
    },
    /// Borrar el expediente abierto, solo de este almacén.
    Delete {
        /// Confirmación expresa del borrado.
        confirmed: bool,
    },
    /// Ofrecer el tramo del expediente abierto a otro destinatario.
    ShareAgain {},
    /// Descartar el borrador y la importación en curso.
    Discard {},
    /// Abrir el ejemplo ficticio.
    Demo {},
    /// Avanzar un paso del ejemplo.
    DemoStep {
        /// La fuente ficticia concede (`true`) o deniega.
        approve: bool,
    },
    /// Presentar al lector ficticio una copia que debe rechazar.
    DemoCheck {
        /// Otro recibo (`true`) o la última entrega alterada.
        different_receipt: bool,
    },
    /// Enseñar lo que conoce el destinatario ficticio.
    DemoRecipient {},
    /// Borrado de pánico.
    Panic {
        /// Qué almacenes se destruyen.
        scope: WipeScope,
        /// Confirmación expresa del borrado.
        confirmed: bool,
    },
    /// Guardar la frase de coacción del modo abierto.
    SetDuress {
        /// Frase real del almacén.
        current: String,
        /// Frase de coacción.
        phrase: String,
        /// La frase de coacción repetida.
        confirmation: String,
    },
    /// Retirar la frase de coacción del modo abierto.
    ClearDuress {},
}
impl Action {
    /// Nombre estable de la acción: el mismo que su etiqueta serde. Es lo único
    /// de una acción que puede salir en el diagnóstico; `Action` no deriva
    /// `Debug` porque transporta frases, búsquedas, etiquetas e identificadores.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Status {} => "status",
            Self::Interact {} => "interact",
            Self::Home {} => "home",
            Self::Lock {} => "lock",
            Self::SelectMode { .. } => "select_mode",
            Self::Unlock { .. } => "unlock",
            Self::List { .. } => "list",
            Self::OpenCase { .. } => "open_case",
            Self::Import {} => "import",
            Self::ReviewPage { .. } => "review_page",
            Self::MarkBarrier { .. } => "mark_barrier",
            Self::SetDateOrder { .. } => "set_date_order",
            Self::PrepareRange { .. } => "prepare_range",
            Self::AcceptRange { .. } => "accept_range",
            Self::PreviewInitial { .. } => "preview_initial",
            Self::Commit { .. } => "commit",
            Self::ChooseExchange {} => "choose_exchange",
            Self::CodesDone {} => "codes_done",
            Self::ScanStart {} => "scan_start",
            Self::ScanFrame { .. } => "scan_frame",
            Self::ScanCancel {} => "scan_cancel",
            Self::AcceptDelivery { .. } => "accept_delivery",
            Self::Decide { .. } => "decide",
            Self::Request { .. } => "request",
            Self::Compare { .. } => "compare",
            Self::CancelRequest { .. } => "cancel_request",
            Self::ReactivateRequest { .. } => "reactivate_request",
            Self::Retry { .. } => "retry",
            Self::Delete { .. } => "delete",
            Self::ShareAgain {} => "share_again",
            Self::Discard {} => "discard",
            Self::Demo {} => "demo",
            Self::DemoStep { .. } => "demo_step",
            Self::DemoCheck { .. } => "demo_check",
            Self::DemoRecipient {} => "demo_recipient",
            Self::Panic { .. } => "panic",
            Self::SetDuress { .. } => "set_duress",
            Self::ClearDuress {} => "clear_duress",
        }
    }
    /// Acciones que no dejan ninguna constancia, ni siquiera su nombre: un
    /// registro que dijera que se configuró una frase de coacción la delataría.
    pub(super) fn is_unlogged(&self) -> bool {
        matches!(self, Self::SetDuress { .. } | Self::ClearDuress {})
    }
    /// Sondeo periódico, señal de actividad o imagen de la cámara: no describe
    /// una decisión del usuario y llega varias veces por segundo.
    pub(super) fn is_polling(&self) -> bool {
        matches!(
            self,
            Self::Status {} | Self::Interact {} | Self::ScanFrame { .. }
        )
    }
}
/// Palabra fija del modo para el diagnóstico.
pub(super) fn mode_token(mode: Option<DesktopMode>) -> &'static str {
    match mode {
        Some(DesktopMode::Source) => "source",
        Some(DesktopMode::Viewer) => "viewer",
        None => "none",
    }
}
