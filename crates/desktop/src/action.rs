//! Acciones que la interfaz puede pedir. `Action` es el contrato de entrada IPC.
pub mod payload;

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

/// Medio que la persona eligió para una salida.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Medium {
    /// Archivo de intercambio, en la ruta que elija en el diálogo.
    File,
    /// Códigos en pantalla, sin archivo.
    Codes,
}
impl Medium {
    /// El medio que indica el campo `codes` de una acción.
    fn of(codes: bool) -> Self {
        if codes { Self::Codes } else { Self::File }
    }
}

/// Lo que la interfaz puede pedir al núcleo. Es una lista cerrada: el JSON
/// lleva el nombre de la acción en `type` y, al mismo nivel, los campos de
/// su carga. Una acción con datos los lleva en el tipo de [`payload`] que se
/// llama como ella.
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
    SelectMode(payload::SelectMode),
    /// Abrir el almacén del modo elegido o, si no existe, crearlo.
    Unlock(payload::Unlock),
    /// Enseñar una página de la lista de expedientes.
    List(payload::List),
    /// Abrir un expediente de la lista.
    OpenCase(payload::OpenCase),
    /// Elegir una conversación exportada e importarla.
    Import(payload::Import),
    /// Enseñar una página de la conversación importada.
    ReviewPage(payload::ReviewPage),
    /// Marcar un registro como barrera que ningún tramo cruza.
    MarkBarrier(payload::MarkBarrier),
    /// Indicar el orden de las fechas cuando el archivo no lo demuestra.
    SetDateOrder(payload::SetDateOrder),
    /// Preparar la revisión de un tramo.
    PrepareRange(payload::PrepareRange),
    /// Aceptar el tramo revisado como borrador.
    AcceptRange(payload::AcceptRange),
    /// Ver lo que recibiría el destinatario de una entrega inicial.
    PreviewInitial(payload::PreviewInitial),
    /// Emitir la entrega inicial revisada o repetir una salida reservada.
    Commit(payload::Commit),
    /// Elegir un archivo de intercambio y abrirlo.
    ChooseExchange(payload::ChooseExchange),
    /// Retirar los códigos de la pantalla.
    CodesDone {},
    /// Abrir el lector de códigos.
    ScanStart {},
    /// Una imagen de la cámara para el lector de códigos.
    ScanFrame(payload::ScanFrame),
    /// Cerrar el lector de códigos.
    ScanCancel {},
    /// Incorporar la entrega revisada.
    AcceptDelivery(payload::AcceptDelivery),
    /// Decidir sobre una petición revisada.
    Decide(payload::Decide),
    /// Pedir una posición privada del expediente abierto.
    Request(payload::Request),
    /// Cotejar el recibo con el identificador que dicta la fuente.
    Compare(payload::Compare),
    /// Cancelar la petición pendiente de una posición.
    CancelRequest(payload::CancelRequest),
    /// Reactivar la petición cancelada de una posición.
    ReactivateRequest(payload::ReactivateRequest),
    /// Volver a enseñar una salida reservada para exportarla otra vez.
    Retry(payload::Retry),
    /// Borrar el expediente abierto, solo de este almacén.
    Delete(payload::Delete),
    /// Ofrecer el tramo del expediente abierto a otro destinatario.
    ShareAgain {},
    /// Descartar el borrador y la importación en curso.
    Discard {},
    /// Dejar la vista de consentimiento sin decidir: se vuelve a aquello de
    /// lo que salió, que se conserva.
    CancelPreview {},
    /// Abrir el ejemplo ficticio con la conversación que redacta la interfaz.
    Demo(payload::Demo),
    /// Avanzar un paso del ejemplo.
    DemoStep(payload::DemoStep),
    /// Presentar al lector ficticio una copia que debe rechazar.
    DemoCheck(payload::DemoCheck),
    /// Enseñar lo que conoce el destinatario ficticio.
    DemoRecipient {},
    /// Borrado de pánico.
    Panic(payload::Panic),
    /// Guardar la frase de coacción del modo abierto.
    SetDuress(payload::SetDuress),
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
            Self::SelectMode(_) => "select_mode",
            Self::Unlock(_) => "unlock",
            Self::List(_) => "list",
            Self::OpenCase(_) => "open_case",
            Self::Import(_) => "import",
            Self::ReviewPage(_) => "review_page",
            Self::MarkBarrier(_) => "mark_barrier",
            Self::SetDateOrder(_) => "set_date_order",
            Self::PrepareRange(_) => "prepare_range",
            Self::AcceptRange(_) => "accept_range",
            Self::PreviewInitial(_) => "preview_initial",
            Self::Commit(_) => "commit",
            Self::ChooseExchange(_) => "choose_exchange",
            Self::CodesDone {} => "codes_done",
            Self::ScanStart {} => "scan_start",
            Self::ScanFrame(_) => "scan_frame",
            Self::ScanCancel {} => "scan_cancel",
            Self::AcceptDelivery(_) => "accept_delivery",
            Self::Decide(_) => "decide",
            Self::Request(_) => "request",
            Self::Compare(_) => "compare",
            Self::CancelRequest(_) => "cancel_request",
            Self::ReactivateRequest(_) => "reactivate_request",
            Self::Retry(_) => "retry",
            Self::Delete(_) => "delete",
            Self::ShareAgain {} => "share_again",
            Self::Discard {} => "discard",
            Self::CancelPreview {} => "cancel_preview",
            Self::Demo(_) => "demo",
            Self::DemoStep(_) => "demo_step",
            Self::DemoCheck(_) => "demo_check",
            Self::DemoRecipient {} => "demo_recipient",
            Self::Panic(_) => "panic",
            Self::SetDuress(_) => "set_duress",
            Self::ClearDuress {} => "clear_duress",
        }
    }
    /// Acciones que no dejan ninguna constancia, ni siquiera su nombre ni la
    /// denegación por bloqueo: un registro que dijera que se configuró una
    /// frase de coacción, o que se intentó, la delataría.
    pub(super) fn is_unlogged(&self) -> bool {
        matches!(self, Self::SetDuress(_) | Self::ClearDuress {})
    }
    /// Acciones que protegen a la persona cerrando o destruyendo: bloquear,
    /// volver al inicio y el borrado de pánico. Quien despacha no puede
    /// anteponerles ningún paso que pueda fallar.
    pub fn is_protective(&self) -> bool {
        matches!(self, Self::Home {} | Self::Lock {} | Self::Panic(_))
    }
    /// Sondeo periódico, señal de actividad o imagen de la cámara: no describe
    /// una decisión del usuario y llega varias veces por segundo.
    pub(super) fn is_polling(&self) -> bool {
        matches!(
            self,
            Self::Status {} | Self::Interact {} | Self::ScanFrame(_)
        )
    }
}
