//! Un método del controlador por acción, repartidos por área. Aquí queda lo
//! que comparten los dos modos: abrir un archivo de intercambio, cerrar una
//! exportación y dejar una vista de consentimiento.
//!
//! Cuatro reglas valen para todos: la sesión se comprueba antes que nada
//! ([`guard`]), lo que se puede rechazar se rechaza antes de preguntar nada
//! a la persona, mientras ella contesta el controlador queda libre, y ni
//! cancelar ni un rechazo destruyen su trabajo (decisiones 0034, 0036 y
//! 0037).
pub(super) mod codes;
mod demo;
mod duress;
mod guard;
mod import;
mod source;
mod vault;
mod viewer;

use super::{
    LOG_TARGET,
    action::{
        Action, Medium,
        payload::{DialogLabel, OutputName},
    },
    controller::Controller,
    failure::{Failure, UI_INPUT, fail},
    question::{FileKind, Paused, Progress, Question},
    view::{Notice, Purpose, Refusal, Screen, private_lines},
};
pub(super) use duress::Unwiped;
use sealedlines_app::{
    self as app, ExportResult, Output, cases::AnyCase, import::OpenedExchange, policy::Validity,
    ports::OpenStore,
};
use sealedlines_protocol::SourcePreview;
pub(super) use source::Emission;
use std::path::PathBuf;

/// Por dónde sale una salida, ya resuelto: códigos en pantalla o el archivo
/// nuevo que la persona eligió.
pub(super) enum Destination {
    /// Códigos en pantalla, sin archivo.
    Codes,
    /// Archivo de intercambio en esta ruta, que no existía al elegirla.
    File(PathBuf),
}
impl Destination {
    /// El medio tal como lo piden los casos de uso.
    pub(super) fn output(&self) -> Output<'_> {
        match self {
            Self::Codes => Output::Codes,
            Self::File(path) => Output::File(path),
        }
    }
}

/// Lo que resultó de preguntar por dónde sale una salida.
pub(super) enum Asked {
    /// Hay destino.
    To(Destination),
    /// No lo hay.
    Not(Unanswered),
}

/// Por qué una salida se quedó sin destino.
pub(super) enum Unanswered {
    /// La persona cerró el diálogo sin elegir.
    Cancelled,
    /// Eligió un archivo que ya existe: no se sustituye.
    Taken,
}

/// Una salida ya comprobada, a falta de saber por dónde sale.
pub(crate) enum Outgoing {
    /// Entrega inicial revisada o salida reservada que se repite.
    Emission {
        /// Lo que se emite.
        emission: Emission,
        /// Vigencia de la vista que se canjeó para emitirlo.
        validity: Validity,
        /// La persona confirma que todo el tramo quedará visible.
        confirm_all: bool,
    },
    /// Ampliación que la fuente concede.
    Grant {
        /// Recibo del expediente.
        id: String,
        /// La petición revisada.
        preview: SourcePreview,
        /// Vigencia de la vista que se canjeó para decidir.
        validity: Validity,
        /// La persona confirma que todo el tramo quedará visible.
        confirm_all: bool,
    },
    /// Petición del lector.
    Request {
        /// Recibo del expediente.
        id: String,
        /// Posición pedida.
        position: u16,
    },
}

/// El archivo elegido ya existe y no se sustituye.
pub(super) fn destination_taken() -> Failure {
    fail(UI_INPUT, Refusal::DestinationTaken)
}
impl Controller {
    /// Atiende una acción con el método que le corresponde. Cada acción
    /// aparece una vez y sin comodín: una nueva no compila hasta tener el
    /// suyo. Las cinco que pueden preguntar algo a la persona devuelven
    /// hasta dónde llegaron; las demás terminan aquí.
    pub(crate) fn handle(&mut self, action: Action) -> Result<Progress, Failure> {
        self.close_reader_before(&action);
        self.admit(&action)?;
        let done = match action {
            Action::Import(import) => return Ok(Self::import(import.filter)),
            Action::ChooseExchange(chosen) => return self.choose_exchange(chosen.filter),
            Action::Commit(commit) => return self.commit(&commit),
            Action::Decide(decide) => return self.decide(&decide),
            Action::Request(request) => return self.request(&request),
            // El sondeo no pide nada: su guarda no exige el almacén abierto
            // y `start` no lo cuenta como actividad. Responde con la
            // proyección del momento, con la inactividad ya comprobada.
            Action::Status {} => Ok(()),
            // La guarda ya exigió el almacén abierto, y `start` anotó la
            // actividad de la persona, que es todo lo que esta acción hace.
            Action::Interact {} => Ok(()),
            Action::Home {} => self.go_home(),
            Action::Lock {} => self.lock_store(),
            Action::SelectMode(chosen) => self.select_mode(chosen.mode),
            Action::Unlock(unlock) => self.unlock(unlock.phrase, unlock.confirmation),
            Action::List(list) => self.list(list.page),
            Action::OpenCase(case) => self.open_case(case.id),
            Action::ReviewPage(review) => self.review_page(review.page, &review.query),
            Action::MarkBarrier(mark) => self.mark_barrier(mark.record),
            Action::SetDateOrder(dates) => self.set_date_order(dates.order()),
            Action::PrepareRange(range) => self.prepare_range(range.start, range.end),
            Action::AcceptRange(accepted) => self.accept_range(accepted.confirmations()),
            Action::PreviewInitial(draft) => self.preview_initial(draft.label, &draft.slots),
            Action::CodesDone {} => self.codes_done(),
            Action::ScanStart {} => self.scan_start(),
            Action::ScanFrame(frame) => self.scan_frame(&frame),
            Action::ScanCancel {} => self.scan_cancel(),
            Action::AcceptDelivery(accepted) => self.accept_delivery(&accepted.preview_id),
            Action::Compare(compare) => self.compare(&compare.id),
            Action::CancelRequest(request) => self.cancel_request(request.position),
            Action::ReactivateRequest(request) => self.reactivate_request(request.position),
            Action::Retry(retry) => self.retry(retry.operation_id()),
            Action::Delete(delete) => self.delete(delete.confirmed),
            Action::ShareAgain {} => self.share_again(),
            Action::Discard {} => self.discard(),
            Action::CancelPreview {} => self.cancel_preview(),
            Action::Demo(demo) => self.demo(demo.wording()),
            Action::DemoStep(step) => self.demo_step(step.decision()),
            Action::DemoCheck(check) => self.demo_check(check.forgery()),
            Action::DemoRecipient {} => self.demo_recipient(),
            Action::Panic(panic) => self.panic(panic.scope, panic.confirmed),
            Action::SetDuress(duress) => self.set_duress(duress),
            Action::ClearDuress {} => self.clear_duress(),
        };
        done.map(|()| Progress::Done)
    }
    /// Sigue la acción que dejó abierta la pregunta `serial`, con lo que la
    /// persona eligió. Es el único sitio en que la sesión se comprueba por
    /// segunda vez: mientras la persona elegía pudo revocarse o caducar, y
    /// con ella se fue lo que la acción dejó a medias. Si otra acción retiró
    /// la pregunta con el almacén abierto, la elección se descarta sin más.
    pub(crate) fn answer(&mut self, serial: u64, chosen: Option<PathBuf>) -> Result<(), Failure> {
        self.require_open()?;
        match self.questions.take(serial) {
            Some(Paused::Import) => self.import_chosen(chosen),
            Some(Paused::Exchange) => self.exchange_chosen(chosen),
            Some(Paused::Output(outgoing)) => {
                let asked = self.asked(chosen);
                self.send(*outgoing, asked)
            }
            None => Ok(()),
        }
    }
    /// Resuelve por dónde sale una salida ya comprobada. Como códigos sale
    /// ya; como archivo hay que preguntar a la persona dónde guardarlo, con
    /// el nombre que la interfaz propone, y la salida espera a la respuesta.
    pub(super) fn ask_where(
        &mut self,
        medium: Medium,
        name: Option<&OutputName>,
        outgoing: Outgoing,
    ) -> Result<Progress, Failure> {
        match medium {
            Medium::Codes => self
                .send(outgoing, Asked::To(Destination::Codes))
                .map(|()| Progress::Done),
            Medium::File => Ok(Progress::Ask(
                Question::Save {
                    name: name.map(OutputName::file),
                },
                Paused::Output(Box::new(outgoing)),
            )),
        }
    }
    /// Lo que la persona contestó al diálogo de guardar. El diálogo del
    /// sistema ofrece reemplazar un archivo existente y una salida nunca
    /// sustituye nada: se detecta aquí, antes de firmar o reservar, para
    /// decirlo en vez de dejar una salida pendiente.
    fn asked(&self, chosen: Option<PathBuf>) -> Asked {
        match chosen {
            None => Asked::Not(Unanswered::Cancelled),
            Some(path) if app::destination_taken(&*self.adapters.files, &path) => {
                Asked::Not(Unanswered::Taken)
            }
            Some(path) => Asked::To(Destination::File(path)),
        }
    }
    /// Saca una salida por donde se resolvió, o la deja como corresponde si
    /// se quedó sin destino.
    fn send(&mut self, outgoing: Outgoing, asked: Asked) -> Result<(), Failure> {
        match outgoing {
            Outgoing::Emission {
                emission,
                validity,
                confirm_all,
            } => {
                let outcome = self.emit(emission, validity, confirm_all, asked);
                self.or_leave_review(outcome)
            }
            Outgoing::Grant {
                id,
                preview,
                validity,
                confirm_all,
            } => {
                let outcome = self.grant(id, preview, validity, confirm_all, asked);
                self.or_leave_review(outcome)
            }
            Outgoing::Request { id, position } => self.ask_source(&id, position, asked),
        }
    }
    /// La persona cerró el diálogo sin elegir dónde guardar: se anota y se
    /// dice. Es lo único de una exportación que nadie más ve.
    pub(super) fn export_cancelled(&mut self) {
        tracing::info!(
            target: LOG_TARGET,
            event_name = "delivery.export_cancelled",
            "Exportación cancelada; no se ha creado un archivo"
        );
        self.display.notice = Some(Notice::ExportCancelled);
    }
    /// La persona cerró el diálogo de guardar una salida que no se pierde
    /// por ello (la entrega inicial, una repetición o una petición): se dice
    /// y se vuelve a aquello de lo que salió, sin comprometer nada. La
    /// cancelación no llega a los casos de uso: solo la conoce quien pregunta.
    pub(super) fn cancel_export(&mut self) -> Result<(), Failure> {
        self.export_cancelled();
        self.back_from_review()
    }
    /// Cierra una exportación y enseña lo que toca. De cada una queda un
    /// solo evento, de quien sabe lo ocurrido: el archivo escrito o pendiente
    /// lo anota la aplicación; los códigos, quien los enseña; la negativa,
    /// la decisión. Aquí solo consta lo que nadie más ve: que la persona
    /// cerró el diálogo sin elegir dónde guardar.
    ///
    /// `case` es el expediente del que salió, tal como lo dejó el caso de
    /// uso: se enseña sin cargarlo otra vez.
    pub(super) fn finish_export(
        &mut self,
        result: ExportResult,
        case: impl Into<AnyCase>,
    ) -> Result<(), Failure> {
        match result {
            ExportResult::Denied => {
                self.display.notice = Some(Notice::RequestDenied);
                self.show_case(case)?;
            }
            ExportResult::Written { .. } => {
                self.display.notice = Some(Notice::FileWritten);
                self.show_case(case)?;
            }
            ExportResult::Pending { .. } => {
                self.display.notice = Some(Notice::FilePending);
                self.show_case(case)?;
            }
            ExportResult::Reserved {
                receipt_id,
                operation_id,
            } => {
                // Si algo impide dibujarla, la salida sigue en el expediente.
                self.show_case(case)?;
                self.show_codes(receipt_id, &operation_id)?;
            }
        }
        Ok(())
    }
    /// Enseña el borrador que hay en memoria.
    fn show_draft(&mut self) -> Result<(), Failure> {
        self.display.screen = Screen::Draft {
            lines: private_lines(self.drafting.draft()?),
        };
        Ok(())
    }
    /// Vuelve a aquello de lo que salió lo que se estaba revisando o
    /// pidiendo, sin decidir nada y sin perder nada: de la vista de una
    /// entrega inicial, al borrador, que sigue en memoria y se puede revisar
    /// otra vez sin rehacer el tramo; de cualquier otra vista y de una
    /// petición, al expediente abierto, o a la lista si no hay ninguno. La
    /// vista que hubiera queda retirada.
    fn back_from_review(&mut self) -> Result<(), Failure> {
        self.focus.ticket.withdraw();
        let of_draft = matches!(
            &self.display.screen,
            Screen::Preview { preview } if preview.purpose == Purpose::Initial
        );
        if of_draft {
            return self.show_draft();
        }
        match self.focus.current.clone() {
            Some(id) => self.open_case(id),
            None => self.list(0),
        }
    }
    /// La persona deja la vista de consentimiento sin decidir.
    fn cancel_preview(&mut self) -> Result<(), Failure> {
        // Sin vista en pantalla no hay nada que dejar.
        if matches!(self.display.screen, Screen::Preview { .. }) {
            self.back_from_review()?;
        }
        Ok(())
    }
    /// Cierra una decisión sobre una vista de consentimiento. Si gastó la
    /// vista y no salió adelante, la vista ya no sirve para decidir nada:
    /// en lugar de dejarla en pantalla se vuelve a aquello de lo que salió,
    /// con el motivo del rechazo, para que un fallo nunca cueste a la persona
    /// su borrador. Una vista que sigue vigente (el rechazo llegó antes de
    /// canjearla) se queda donde está.
    pub(super) fn or_leave_review<T>(&mut self, outcome: Result<T, Failure>) -> Result<T, Failure> {
        let spent =
            matches!(self.display.screen, Screen::Preview { .. }) && !self.focus.ticket.is_shown();
        if outcome.is_err() && spent {
            // Si ni siquiera se puede volver, la pantalla queda como estaba
            // y el motivo que se dice es el del rechazo original.
            self.back_from_review().ok();
        }
        outcome
    }
    /// Exige que el expediente abierto del lector admita intercambios: la
    /// misma regla que proyecta `can_exchange`. El almacén abierto ya lo
    /// exigió la guarda de la acción.
    pub(super) fn require_exchange(&self) -> Result<(), Failure> {
        if let (Some(OpenStore::Viewer(store)), Some(id)) =
            (&self.session.vault, &self.focus.current)
        {
            app::cases::check_exchange(&**store, id)?;
        }
        Ok(())
    }
    fn choose_exchange(&mut self, filter: DialogLabel) -> Result<Progress, Failure> {
        self.require_exchange()?;
        Ok(Progress::Ask(
            Question::Open {
                kind: FileKind::Exchange,
                filter,
            },
            Paused::Exchange,
        ))
    }
    /// Abre el archivo de intercambio que la persona eligió, si eligió uno.
    fn exchange_chosen(&mut self, chosen: Option<PathBuf>) -> Result<(), Failure> {
        let Some(path) = chosen else {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "exchange.dialog_cancelled",
                mode = self.session.mode_token(),
                "Selección de archivo de intercambio cancelada"
            );
            return Ok(());
        };
        let bytes = app::import::read_exchange(&*self.adapters.files, &path)?;
        self.open_exchange(bytes)
    }
    /// Bytes de un archivo de intercambio, vengan del diálogo o de la cámara:
    /// las mismas comprobaciones y la misma vista de decisión. Qué abre cada
    /// modo lo decide el caso de uso.
    pub(super) fn open_exchange(&mut self, bytes: Vec<u8>) -> Result<(), Failure> {
        let incoming = app::import::classify(bytes)?;
        let (kind, size) = (incoming.kind().as_str(), incoming.size());
        let (store, adapters) = self.any_store()?;
        match app::import::open_exchange(&store, &*adapters.clock, incoming)? {
            OpenedExchange::Request(request) => self.review_request(*request),
            OpenedExchange::Delivery(delivery) => self.review_delivery(delivery),
        }
        // Solo tras superar el modo y las comprobaciones: el archivo
        // queda a la espera de la decisión, sin aceptar todavía.
        tracing::info!(
            target: LOG_TARGET,
            event_name = "exchange.opened",
            mode = self.session.mode_token(),
            kind,
            bytes = size,
            "Archivo de intercambio comprobado; pendiente de decisión"
        );
        Ok(())
    }
}
