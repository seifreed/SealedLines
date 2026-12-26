//! Lo que cada acción exige antes de que su método haga nada. Es una tabla,
//! no una costumbre: el despacho la aplica a todas las acciones, así que el
//! orden de las respuestas no depende de cómo esté escrito cada método.
//! Primero la sesión (almacén abierto y del modo que toca) y después el
//! trabajo a medias; solo entonces el método mira lo demás.
//!
//! La tabla es la única comprobación previa: ningún método la repite al
//! empezar. La sesión solo se mira otra vez en dos sitios, y ninguno es una
//! segunda regla. Uno es la respuesta a una pregunta
//! ([`Controller::answer`]): mientras la persona elegía un archivo la sesión
//! pudo revocarse o caducar. El otro son los accesos al almacén (`store`,
//! `source` y `viewer`), que comprueban la inactividad y el modo porque sin
//! ellos no hay almacén que devolver; los usan también métodos a los que se
//! llega por dentro, desde otra acción. Los puertos de intercambio solo
//! exigen que haya almacén y que sea del modo que toca.
use super::super::{
    action::{Action, DesktopMode},
    controller::Controller,
    failure::{Failure, UI_STATE, fail},
    view::Refusal,
};

/// Lo que una acción exige de la sesión.
#[derive(Clone, Copy)]
enum Session {
    /// Nada: vale con el almacén cerrado. El sondeo, lo que cierra o
    /// destruye, elegir modo, abrir el almacén y el ejemplo ficticio.
    Free,
    /// El almacén abierto, del modo que sea.
    Open,
    /// El almacén abierto y del modo dado.
    Role(DesktopMode),
}

/// Lo que una acción hace con el trabajo a medias de la fuente (la
/// conversación importada, el tramo en revisión, el borrador), que solo
/// vive en memoria.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Work {
    /// Lo deja como está, trabaja con él o lo descarta porque la persona lo
    /// pide: con «descartar», con el borrado de pánico, o cerrando el
    /// almacén (bloquear, volver al inicio, cambiar de modo o abrir el
    /// ejemplo), que lo dice con el aviso de cierre.
    Keeps,
    /// Lleva a otra parte: con trabajo a medias lo dejaría en memoria sin
    /// pantalla desde la que seguir, o lo sustituiría sin decirlo. Se
    /// rechaza hasta que la persona lo termine o lo descarte.
    LeavesIt,
}

/// Lo que una acción exige antes de empezar.
#[derive(Clone, Copy)]
struct Guard {
    session: Session,
    work: Work,
}

/// Exige el almacén abierto.
const OPEN: Guard = Guard {
    session: Session::Open,
    work: Work::Keeps,
};
/// No exige nada.
const FREE: Guard = Guard {
    session: Session::Free,
    work: Work::Keeps,
};
/// Exige el almacén de la fuente abierto.
const SOURCE: Guard = Guard {
    session: Session::Role(DesktopMode::Source),
    work: Work::Keeps,
};
/// Exige el almacén del lector abierto.
const VIEWER: Guard = Guard {
    session: Session::Role(DesktopMode::Viewer),
    work: Work::Keeps,
};

impl Guard {
    /// La misma guarda para una acción que lleva a otra parte.
    const fn elsewhere(self) -> Self {
        Self {
            work: Work::LeavesIt,
            ..self
        }
    }

    /// La guarda de cada acción. Cada una aparece una vez y sin comodín:
    /// una nueva no compila hasta decir qué exige.
    const fn of(action: &Action) -> Self {
        match action {
            Action::Status {}
            | Action::Home {}
            | Action::Lock {}
            | Action::SelectMode(_)
            | Action::Unlock(_)
            | Action::Demo(_)
            | Action::DemoStep(_)
            | Action::DemoCheck(_)
            | Action::DemoRecipient {}
            | Action::Panic(_) => FREE,
            Action::Interact {}
            | Action::Commit(_)
            | Action::CodesDone {}
            | Action::ScanFrame(_)
            | Action::ScanCancel {}
            | Action::Discard {}
            | Action::CancelPreview {}
            | Action::SetDuress(_)
            | Action::ClearDuress {} => OPEN,
            Action::List(_)
            | Action::OpenCase(_)
            | Action::ChooseExchange(_)
            | Action::ScanStart {}
            | Action::Retry(_)
            | Action::Delete(_) => OPEN.elsewhere(),
            Action::Import(_)
            | Action::ReviewPage(_)
            | Action::MarkBarrier(_)
            | Action::SetDateOrder(_)
            | Action::PrepareRange(_)
            | Action::AcceptRange(_)
            | Action::PreviewInitial(_)
            | Action::Decide(_) => SOURCE,
            Action::ShareAgain {} => SOURCE.elsewhere(),
            Action::AcceptDelivery(_)
            | Action::Request(_)
            | Action::Compare(_)
            | Action::CancelRequest(_)
            | Action::ReactivateRequest(_) => VIEWER,
        }
    }
}

impl Controller {
    /// Comprueba lo que `action` exige antes de empezar: la sesión primero.
    /// Tras un bloqueo por inactividad toda acción que necesita el almacén
    /// contesta que está bloqueado, y no lo que le faltaría además.
    pub(super) fn admit(&mut self, action: &Action) -> Result<(), Failure> {
        let guard = Guard::of(action);
        match guard.session {
            Session::Free => {}
            // Las acciones sin constancia tampoco dejan la de su rechazo:
            // una denegación sin operación al lado solo podría ser suya.
            Session::Open if action.is_unlogged() => self.require_open_unlogged()?,
            Session::Open => self.require_open()?,
            Session::Role(mode) => self.role(mode)?,
        }
        if guard.work == Work::LeavesIt && self.drafting.in_progress() {
            return Err(fail(UI_STATE, Refusal::FinishDraft));
        }
        Ok(())
    }
}
