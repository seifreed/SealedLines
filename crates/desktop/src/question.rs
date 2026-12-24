//! Preguntas a la persona: elegir un archivo o decir dónde guardar una
//! salida. Solo puede hacerlas quien tiene la ventana, y la persona tarda lo
//! que quiera en contestar, así que una acción que pregunta se parte en dos:
//! [`Controller::begin`](super::Controller::begin) deja la pregunta abierta y
//! devuelve qué preguntar, y
//! [`Controller::resume`](super::Controller::resume) sigue con la respuesta.
//! Entre una y otra el controlador queda libre: quien lo comparte entre
//! hilos suelta su candado, y bloquear, revocar o borrar no esperan a nadie
//! (decisión 0037).
use super::{action::payload::DialogLabel, handlers::Outgoing, view::View};
use std::path::PathBuf;

/// Qué clase de archivo se pide a la persona que elija.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// Conversación exportada: `.txt` de WhatsApp o `.json` de Telegram.
    Transcript,
    /// Archivo de intercambio `.slines`.
    Exchange,
}

/// Lo que hay que preguntar a la persona.
pub enum Question {
    /// Elegir un archivo existente.
    Open {
        /// Clase de archivo.
        kind: FileKind,
        /// Nombre que la interfaz da al filtro, en su idioma.
        filter: DialogLabel,
    },
    /// Decir dónde guardar una salida.
    Save {
        /// Nombre de archivo que se propone, si la interfaz envió uno.
        name: Option<String>,
    },
}

/// Diálogos nativos de archivo, que solo puede abrir quien tiene la ventana.
/// El controlador no ve el sistema de archivos: recibe la ruta que la
/// persona eligió, o `None` si canceló.
pub trait Dialogs {
    /// Pide elegir un archivo existente de la clase dada. `filter` es el
    /// nombre que la interfaz da al filtro, en su idioma.
    fn open(&self, kind: FileKind, filter: &DialogLabel) -> Option<PathBuf>;
    /// Pide dónde guardar una salida, con `name` como nombre propuesto.
    fn save(&self, name: Option<&str>) -> Option<PathBuf>;
}

/// Pregunta abierta por una acción. Quien la recibe la hace con el
/// controlador libre y devuelve la respuesta a
/// [`Controller::resume`](super::Controller::resume). No lleva nada de lo
/// que la acción dejó a medias: eso se queda en el controlador, que lo
/// descarta si la sesión se cierra antes de la respuesta.
pub struct Asking {
    /// Número de la pregunta: la respuesta solo vale para la que sigue
    /// abierta.
    pub(super) serial: u64,
    /// Lo que hay que preguntar.
    pub(super) question: Question,
    /// La operación del diagnóstico, que sigue al contestar.
    pub(super) span: tracing::Span,
}
impl Asking {
    /// Lo que hay que preguntar.
    pub fn question(&self) -> &Question {
        &self.question
    }
    /// Hace la pregunta con `dialogs` y devuelve lo que la persona eligió.
    pub fn put_to(&self, dialogs: &dyn Dialogs) -> Option<PathBuf> {
        match &self.question {
            Question::Open { kind, filter } => dialogs.open(*kind, filter),
            Question::Save { name } => dialogs.save(name.as_deref()),
        }
    }
}

/// Lo que deja empezar una acción.
pub enum Step {
    /// La acción terminó: esta es su proyección.
    Done(Box<View>),
    /// Hay que preguntar algo a la persona antes de seguir.
    Ask(Asking),
}

/// Lo que una acción dejó a medias al preguntar.
pub(super) enum Paused {
    /// Importar la conversación que se elija.
    Import,
    /// Abrir el archivo de intercambio que se elija.
    Exchange,
    /// Sacar una salida por el archivo que se elija.
    Output(Box<Outgoing>),
}

/// Hasta dónde llegó el método de una acción.
pub(super) enum Progress {
    /// Terminó.
    Done,
    /// Necesita una respuesta para seguir.
    Ask(Question, Paused),
}

/// La pregunta abierta del controlador. Hay una como mucho: la que sigue
/// esperando respuesta.
#[derive(Default)]
pub(super) struct Questions {
    /// Preguntas hechas hasta ahora; numera la siguiente.
    asked: u64,
    /// Lo que quedó a medias, con el número de su pregunta.
    open: Option<(u64, Paused)>,
}
impl Questions {
    /// Deja abierta una pregunta y devuelve su número.
    pub(super) fn open(&mut self, paused: Paused) -> u64 {
        self.asked = self.asked.wrapping_add(1);
        self.open = Some((self.asked, paused));
        self.asked
    }
    /// Retira la pregunta abierta y descarta lo que dejó a medias: la
    /// respuesta que llegue después no vale para nada.
    pub(super) fn withdraw(&mut self) {
        self.open = None;
    }
    /// La pregunta `serial` sigue abierta.
    pub(super) fn awaits(&self, serial: u64) -> bool {
        matches!(self.open, Some((open, _)) if open == serial)
    }
    /// Lo que dejó a medias la pregunta `serial`, si sigue abierta.
    pub(super) fn take(&mut self, serial: u64) -> Option<Paused> {
        match self.open.take() {
            Some((open, paused)) if open == serial => Some(paused),
            other => {
                self.open = other;
                None
            }
        }
    }
}
