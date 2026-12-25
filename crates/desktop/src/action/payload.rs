//! Carga de cada acción que lleva datos: un tipo por acción, con el mismo
//! nombre que su variante de [`Action`](super::Action). El JSON de la carga
//! son sus campos, sin envoltura; ninguna admite campos desconocidos. Donde
//! la interfaz envía un booleano, la carga lo traduce aquí al tipo que
//! entiende el caso de uso.
use super::{DesktopMode, Medium, WipeScope};
use sealedlines_app::{OperationId, demo::Forgery};
use sealedlines_protocol::{
    Decision,
    transcript::{Confirmations, DateOrder},
};
use serde::Deserialize;
use zeroize::Zeroizing;

/// Decisión de la fuente tal como la envía la interfaz.
fn decision(approve: bool, confirm_all: bool) -> Decision {
    if approve {
        Decision::Approve { confirm_all }
    } else {
        Decision::Deny
    }
}

/// Nombre que un diálogo nativo de archivos da a su filtro, en el idioma de
/// la interfaz. Lo redacta la interfaz con su catálogo, porque el núcleo no
/// escribe textos (decisiones 0026 y 0030), y viaja con la acción que abre
/// el diálogo. El núcleo no lo lee, no lo guarda y no lo registra: lo entrega
/// tal cual a quien abre el diálogo. Por eso se acota aquí, al leerlo: una
/// línea con algo escrito y de 64 caracteres como mucho. Los demás textos de
/// una acción no se acotan al leerlos: los interpreta su caso de uso.
#[derive(Deserialize)]
#[serde(try_from = "String")]
pub struct DialogLabel(String);
impl DialogLabel {
    /// Caracteres que admite el nombre de un filtro.
    const MAX_CHARS: usize = 64;
    /// El nombre, para el diálogo.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl TryFrom<String> for DialogLabel {
    type Error = &'static str;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        let written = !text.trim().is_empty();
        let one_line = !text.chars().any(char::is_control);
        if written && one_line && text.chars().count() <= Self::MAX_CHARS {
            Ok(Self(text))
        } else {
            Err("dialog label must be one written line within its limit")
        }
    }
}

/// Nombre que se propone para el archivo de una salida, sin extensión y en
/// el idioma de la interfaz. Como el del filtro, lo redacta la interfaz con
/// su catálogo, según la clase de salida que el núcleo le dijo que era, y
/// viaja con la acción que puede abrir el diálogo de guardar. El núcleo solo
/// le añade la extensión de los archivos de intercambio: no lo guarda ni lo
/// registra. Llega acotado: una línea con algo escrito, de 64 caracteres
/// como mucho, que no empieza por punto ni lleva separadores de ruta, para
/// que no pueda proponer otra carpeta ni un archivo oculto.
#[derive(Deserialize)]
#[serde(try_from = "String")]
pub struct OutputName(String);
impl OutputName {
    /// Caracteres que admite el nombre.
    const MAX_CHARS: usize = 64;
    /// Extensión de los archivos de intercambio.
    const EXTENSION: &'static str = "slines";
    /// El nombre de archivo que se propone en el diálogo de guardar.
    pub fn file(&self) -> String {
        format!("{}.{}", self.0, Self::EXTENSION)
    }
}
impl TryFrom<String> for OutputName {
    type Error = &'static str;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        let written = !text.trim().is_empty();
        let plain = !text
            .chars()
            .any(|letter| letter.is_control() || matches!(letter, '/' | '\\' | ':'));
        let shown = !text.starts_with('.');
        if written && plain && shown && text.chars().count() <= Self::MAX_CHARS {
            Ok(Self(text))
        } else {
            Err("output name must be one plain written line within its limit")
        }
    }
}

/// Elegir el modo de trabajo.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectMode {
    /// Modo elegido.
    pub mode: DesktopMode,
}

/// Abrir el almacén del modo elegido o, si no existe, crearlo.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unlock {
    /// Frase del almacén.
    pub phrase: Zeroizing<String>,
    /// La frase repetida; solo hace falta para crear.
    pub confirmation: Option<Zeroizing<String>>,
}

/// Enseñar una página de la lista de expedientes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct List {
    /// Página, desde 0.
    pub page: usize,
}

/// Abrir un expediente de la lista.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenCase {
    /// Identificador de su recibo.
    pub id: String,
}

/// Elegir una conversación exportada e importarla.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    /// Nombre del filtro del diálogo que la elige.
    pub filter: DialogLabel,
}

/// Elegir un archivo de intercambio y abrirlo.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChooseExchange {
    /// Nombre del filtro del diálogo que lo elige.
    pub filter: DialogLabel,
}

/// Enseñar una página de la conversación importada.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewPage {
    /// Página, desde 0.
    pub page: usize,
    /// Texto buscado; vacío para verlo todo.
    pub query: String,
}

/// Marcar un registro como barrera que ningún tramo cruza.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkBarrier {
    /// Número del registro, desde 1.
    pub record: usize,
}

/// Indicar el orden de las fechas cuando el archivo no lo demuestra.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetDateOrder {
    /// El día va antes que el mes.
    pub day_first: bool,
}
impl SetDateOrder {
    /// El orden indicado.
    pub(crate) fn order(&self) -> DateOrder {
        if self.day_first {
            DateOrder::DayMonth
        } else {
            DateOrder::MonthDay
        }
    }
}

/// Preparar la revisión de un tramo.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrepareRange {
    /// Primer registro del tramo, desde 1.
    pub start: usize,
    /// Último registro del tramo.
    pub end: usize,
}

/// Aceptar el tramo revisado como borrador.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptRange {
    /// Confirma los extremos.
    pub boundaries: bool,
    /// Confirma los participantes.
    pub participants: bool,
    /// Confirma haber leído los avisos.
    pub warnings: bool,
}
impl AcceptRange {
    /// Las tres confirmaciones, como las exige el dominio.
    pub(crate) fn confirmations(&self) -> Confirmations {
        Confirmations {
            boundaries: self.boundaries,
            participants: self.participants,
            warnings: self.warnings,
        }
    }
}

/// Ver lo que recibiría el destinatario de una entrega inicial.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewInitial {
    /// Etiqueta local del destinatario.
    pub label: String,
    /// Mensajes del borrador que se entregarían, por su número de orden en
    /// él (desde 1). No son posiciones del recibo: el recibo aún no existe
    /// y, en el formato v2, el tramo empieza en una posición que no se
    /// conoce hasta firmarlo; el caso de uso los traduce.
    pub slots: Vec<u16>,
}

/// Emitir la entrega inicial revisada o repetir una salida reservada.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Commit {
    /// Vista de consentimiento que se revisó.
    pub preview_id: String,
    /// Confirma que todo el tramo quedará visible.
    pub confirm_all: bool,
    /// Mostrar la salida como códigos en lugar de guardar un archivo.
    #[serde(default)]
    pub codes: bool,
    /// Nombre que la interfaz propone para el archivo, si la salida va a
    /// uno. Sin él, el diálogo de guardar no propone ninguno.
    #[serde(default)]
    pub file: Option<OutputName>,
}
impl Commit {
    /// Medio elegido para la salida.
    pub(crate) fn medium(&self) -> Medium {
        Medium::of(self.codes)
    }
}

/// Una imagen de la cámara para el lector de códigos.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScanFrame {
    /// Ancho, en píxeles.
    pub width: usize,
    /// Alto, en píxeles.
    pub height: usize,
    /// Luminancia por filas, un byte por píxel, en base64.
    pub luma: String,
}

/// Incorporar la entrega revisada.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptDelivery {
    /// Vista de consentimiento que se revisó.
    pub preview_id: String,
}

/// Decidir sobre una petición revisada.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decide {
    /// Vista de consentimiento que se revisó.
    pub preview_id: String,
    /// Conceder (`true`) o denegar.
    pub approve: bool,
    /// Confirma que todo el tramo quedará visible.
    pub confirm_all: bool,
    /// Mostrar la ampliación como códigos en lugar de guardar un archivo.
    #[serde(default)]
    pub codes: bool,
    /// Nombre que la interfaz propone para el archivo, si la salida va a
    /// uno. Sin él, el diálogo de guardar no propone ninguno.
    #[serde(default)]
    pub file: Option<OutputName>,
}
impl Decide {
    /// La decisión de la fuente.
    pub(crate) fn decision(&self) -> Decision {
        decision(self.approve, self.confirm_all)
    }
    /// Medio elegido para la ampliación.
    pub(crate) fn medium(&self) -> Medium {
        Medium::of(self.codes)
    }
}

/// Pedir una posición privada del expediente abierto.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// Posición pedida.
    pub position: u16,
    /// Mostrar la petición como códigos en lugar de guardar un archivo.
    #[serde(default)]
    pub codes: bool,
    /// Nombre que la interfaz propone para el archivo, si la salida va a
    /// uno. Sin él, el diálogo de guardar no propone ninguno.
    #[serde(default)]
    pub file: Option<OutputName>,
}
impl Request {
    /// Medio elegido para la petición.
    pub(crate) fn medium(&self) -> Medium {
        Medium::of(self.codes)
    }
}

/// Cotejar el recibo con el identificador que dicta la fuente.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compare {
    /// Identificador dictado.
    pub id: String,
}

/// Cancelar la petición pendiente de una posición.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CancelRequest {
    /// Posición de la petición.
    pub position: u16,
}

/// Reactivar la petición cancelada de una posición.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactivateRequest {
    /// Posición de la petición.
    pub position: u16,
}

/// Volver a enseñar una salida reservada para exportarla otra vez.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retry {
    /// Nombre de la salida, tal como lo lista el expediente.
    pub operation: String,
}
impl Retry {
    /// La salida nombrada.
    pub(crate) fn operation_id(self) -> OperationId {
        OperationId::from_stored(self.operation)
    }
}

/// Borrar el expediente abierto, solo de este almacén.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delete {
    /// Confirmación expresa del borrado.
    pub confirmed: bool,
}

/// Abrir el ejemplo ficticio. La interfaz redacta la conversación sintética
/// en el idioma de la persona: el núcleo pone el guion y no escribe textos.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demo {
    /// Etiqueta del destinatario ficticio.
    pub label: String,
    /// Etiqueta de otro destinatario ficticio, para la copia con otro recibo.
    pub other_label: String,
    /// Texto de cada mensaje de la conversación, en orden.
    pub texts: Vec<String>,
}
impl Demo {
    /// Los textos tal como los pide la aplicación.
    pub(crate) fn wording(self) -> sealedlines_app::demo::Wording {
        sealedlines_app::demo::Wording {
            label: self.label,
            other_label: self.other_label,
            texts: self.texts,
        }
    }
}

/// Avanzar un paso del ejemplo.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoStep {
    /// La fuente ficticia concede (`true`) o deniega.
    pub approve: bool,
}
impl DemoStep {
    /// La decisión de la fuente ficticia: el ejemplo nunca deja todo el
    /// tramo a la vista.
    pub(crate) fn decision(&self) -> Decision {
        decision(self.approve, false)
    }
}

/// Presentar al lector ficticio una copia que debe rechazar.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoCheck {
    /// Otro recibo (`true`) o la última entrega alterada.
    pub different_receipt: bool,
}
impl DemoCheck {
    /// La copia que se presenta.
    pub(crate) fn forgery(&self) -> Forgery {
        if self.different_receipt {
            Forgery::OtherReceipt
        } else {
            Forgery::Tampered
        }
    }
}

/// Borrado de pánico.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panic {
    /// Qué almacenes se destruyen.
    pub scope: WipeScope,
    /// Confirmación expresa del borrado.
    pub confirmed: bool,
}

/// Guardar la frase de coacción del modo abierto.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetDuress {
    /// Frase real del almacén.
    pub current: Zeroizing<String>,
    /// Frase de coacción.
    pub phrase: Zeroizing<String>,
    /// La frase de coacción repetida.
    pub confirmation: Zeroizing<String>,
}
