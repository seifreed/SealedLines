//! Un método del controlador por acción, repartidos por área. Aquí queda lo
//! que comparten los dos modos: abrir un archivo de intercambio, cerrar una
//! exportación y dejar una vista de consentimiento.
//!
//! Tres reglas valen para todos: la sesión se comprueba antes que nada
//! ([`guard`]), lo que se puede rechazar se rechaza antes de abrir un diálogo
//! nativo, y ni cancelar ni un rechazo destruyen el trabajo de la persona
//! (decisiones 0034 y 0036).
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
    action::{Action, Medium, payload::DialogLabel},
    controller::{Controller, Dialogs, FileKind},
    failure::{Failure, UI_INPUT, fail},
    view::{Notice, Purpose, Refusal, Screen, private_lines},
};
use sealedlines_app::{
    self as app, ExportResult, Output, import::OpenedExchange, ports::OpenStore,
};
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
    /// La persona cerró el diálogo sin elegir.
    Cancelled,
    /// Eligió un archivo que ya existe: no se sustituye.
    Taken,
}

/// El archivo elegido ya existe y no se sustituye.
pub(super) fn destination_taken() -> Failure {
    fail(UI_INPUT, Refusal::DestinationTaken)
}
impl Controller {
    /// Atiende una acción con el método que le corresponde. Cada acción
    /// aparece una vez y sin comodín: una nueva no compila hasta tener el
    /// suyo.
    pub(crate) fn handle(&mut self, action: Action, dialogs: &dyn Dialogs) -> Result<(), Failure> {
        self.close_reader_before(&action);
        self.admit(&action)?;
        match action {
            Action::Status {} => Ok(()),
            Action::Interact {} => self.interact(),
            Action::Home {} => self.go_home(),
            Action::Lock {} => self.lock_store(),
            Action::SelectMode(chosen) => self.select_mode(chosen.mode),
            Action::Unlock(unlock) => self.unlock(unlock.phrase, unlock.confirmation),
            Action::List(list) => self.list(list.page),
            Action::OpenCase(case) => self.open_case(case.id),
            Action::Import(import) => self.import(&import.filter, dialogs),
            Action::ReviewPage(review) => self.review_page(review.page, &review.query),
            Action::MarkBarrier(mark) => self.mark_barrier(mark.record),
            Action::SetDateOrder(dates) => self.set_date_order(dates.order()),
            Action::PrepareRange(range) => self.prepare_range(range.start, range.end),
            Action::AcceptRange(accepted) => self.accept_range(accepted.confirmations()),
            Action::PreviewInitial(draft) => self.preview_initial(draft.label, &draft.slots),
            Action::Commit(commit) => self.commit(&commit, dialogs),
            Action::ChooseExchange(chosen) => self.choose_exchange(&chosen.filter, dialogs),
            Action::CodesDone {} => self.codes_done(),
            Action::ScanStart {} => self.scan_start(),
            Action::ScanFrame(frame) => self.scan_frame(&frame),
            Action::ScanCancel {} => self.scan_cancel(),
            Action::AcceptDelivery(accepted) => self.accept_delivery(&accepted.preview_id),
            Action::Decide(decide) => self.decide(&decide, dialogs),
            Action::Request(request) => self.request(request.position, request.medium(), dialogs),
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
        }
    }
    /// Resuelve por dónde sale una salida. Como archivo pregunta a la
    /// persona dónde guardarlo, con `name` como nombre propuesto. El diálogo
    /// del sistema ofrece reemplazar un archivo existente y una salida nunca
    /// sustituye nada: se detecta aquí, antes de firmar o reservar, para
    /// decirlo en vez de dejar una salida pendiente. Mientras el diálogo
    /// está abierto la sesión puede revocarse: se comprueba al volver.
    pub(super) fn ask_where(
        &mut self,
        medium: Medium,
        name: &str,
        dialogs: &dyn Dialogs,
    ) -> Result<Asked, Failure> {
        let path = match medium {
            Medium::Codes => None,
            Medium::File => dialogs.save(name),
        };
        self.require_open()?;
        Ok(match (medium, path) {
            (Medium::Codes, _) => Asked::To(Destination::Codes),
            (Medium::File, None) => Asked::Cancelled,
            (Medium::File, Some(path)) if app::destination_taken(&*self.adapters.files, &path) => {
                Asked::Taken
            }
            (Medium::File, Some(path)) => Asked::To(Destination::File(path)),
        })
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
    /// Cierra una exportación y enseña lo que toca. De cada una queda un
    /// solo evento, de quien sabe lo ocurrido: el archivo escrito o pendiente
    /// lo anota la aplicación; los códigos, quien los enseña; la negativa,
    /// la decisión. Aquí solo consta lo que nadie más ve: que la persona
    /// cerró el diálogo sin elegir dónde guardar.
    fn finish_export(&mut self, result: ExportResult) -> Result<(), Failure> {
        match result {
            ExportResult::Cancelled => {
                self.export_cancelled();
                self.back_from_review()?;
            }
            ExportResult::Denied => {
                self.display.notice = Some(Notice::RequestDenied);
                self.open_case(self.id()?)?;
            }
            ExportResult::Written { receipt_id, .. } => {
                self.display.notice = Some(Notice::FileWritten);
                self.open_case(receipt_id)?;
            }
            ExportResult::Pending { receipt_id, .. } => {
                self.display.notice = Some(Notice::FilePending);
                self.open_case(receipt_id)?;
            }
            ExportResult::Reserved {
                receipt_id,
                operation_id,
            } => {
                // Si algo impide dibujarla, la salida sigue en el expediente.
                self.open_case(receipt_id.clone())?;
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
        self.require_open()?;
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
    fn or_leave_review(&mut self, outcome: Result<(), Failure>) -> Result<(), Failure> {
        let spent =
            matches!(self.display.screen, Screen::Preview { .. }) && !self.focus.ticket.is_shown();
        if outcome.is_err() && spent {
            // Si ni siquiera se puede volver, la pantalla queda como estaba
            // y el motivo que se dice es el del rechazo original.
            self.back_from_review().ok();
        }
        outcome
    }
    /// Exige el almacén abierto y que el expediente abierto del lector admita
    /// intercambios: la misma regla que proyecta `can_exchange`.
    pub(super) fn require_exchange(&mut self) -> Result<(), Failure> {
        self.require_open()?;
        if let (Some(OpenStore::Viewer(store)), Some(id)) =
            (&self.session.vault, &self.focus.current)
        {
            app::cases::check_exchange(&**store, id)?;
        }
        Ok(())
    }
    fn choose_exchange(
        &mut self,
        filter: &DialogLabel,
        dialogs: &dyn Dialogs,
    ) -> Result<(), Failure> {
        self.require_exchange()?;
        let path = dialogs.open(FileKind::Exchange, filter);
        self.require_open()?;
        if path.is_none() {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "exchange.dialog_cancelled",
                mode = self.session.mode_token(),
                "Selección de archivo de intercambio cancelada"
            );
        }
        if let Some(path) = path {
            let bytes = app::import::read_exchange(&*self.adapters.files, &path)?;
            self.open_exchange(bytes)?;
        }
        Ok(())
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
