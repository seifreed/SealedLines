//! Sesión: modo elegido, almacén abierto, inactividad, guardas de acceso y el
//! tique que ata cada decisión a la vista de consentimiento que se revisó.
use super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::Controller,
    failure::{Failure, UI_LOCKED, UI_MODE, UI_STATE, UI_TICKET, fail},
    ids,
    view::{PreviewView, Purpose, Refusal, Screen},
};
use sealedlines_app::{
    OperationId,
    import::IncomingDelivery,
    ports::{CaseStore, Exchange, OpenStore},
};
use sealedlines_protocol::{PREVIEW_LIFETIME, SourceCase, SourcePreview};
use std::time::Duration;

/// Palabra del diagnóstico cuando no hay modo elegido.
const NO_MODE_TOKEN: &str = "none";
/// Sin actividad de la persona durante este tiempo, el almacén se bloquea.
const IDLE_LIMIT: Duration = Duration::from_secs(300);
/// Una vista de consentimiento deja de valer pasado este tiempo: el mismo
/// que el dominio da a la vista previa que hay detrás.
const TICKET_LIFETIME: Duration = PREVIEW_LIFETIME;

pub(super) struct Session {
    pub(super) mode: Option<DesktopMode>,
    pub(super) vault: Option<OpenStore>,
    /// Hora de pared de la última acción de la persona.
    pub(super) last_activity: Duration,
}
impl Session {
    pub(super) fn new(now: Duration) -> Self {
        Self {
            mode: None,
            vault: None,
            last_activity: now,
        }
    }
    /// Palabra fija del modo para el diagnóstico: la que le da la
    /// aplicación, o que no hay ninguno elegido.
    pub(super) fn mode_token(&self) -> &'static str {
        self.mode.map_or(NO_MODE_TOKEN, |mode| mode.core().name())
    }
}

/// Lo que espera a la decisión de la persona tras una vista de consentimiento.
pub(super) enum Pending {
    Initial {
        source: Box<SourceCase>,
        preview: SourcePreview,
    },
    Grant {
        id: String,
        preview: SourcePreview,
    },
    Delivery(IncomingDelivery),
    /// Salida reservada que se quiere exportar otra vez.
    Retry {
        /// Recibo del expediente.
        id: String,
        /// Salida reservada.
        operation_id: OperationId,
    },
}
impl Pending {
    fn purpose(&self) -> Purpose {
        match self {
            Self::Initial { .. } => Purpose::Initial,
            Self::Grant { .. } => Purpose::Grant,
            Self::Delivery(_) => Purpose::Delivery,
            Self::Retry { .. } => Purpose::Retry,
        }
    }
}
pub(super) struct Ticket {
    id: String,
    /// Hora de pared en que se enseñó la vista.
    pub(super) created: Duration,
    pending: Pending,
}
impl Ticket {
    /// Caducado, o emitido después de `now`: el reloj retrocedió.
    fn expired(&self, now: Duration) -> bool {
        now.checked_sub(self.created)
            .is_none_or(|age| age >= TICKET_LIFETIME)
    }
}
/// Expediente abierto y vista de consentimiento en curso.
#[derive(Default)]
pub(super) struct Focus {
    pub(super) current: Option<String>,
    pub(super) ticket: Option<Ticket>,
}

fn locked() -> Failure {
    fail(UI_LOCKED, Refusal::UnlockFirst)
}

impl Controller {
    /// Anota que la persona acaba de hacer algo.
    pub(super) fn touch(&mut self) {
        self.session.last_activity = self.adapters.clock.wall();
    }
    pub(super) fn check_time(&mut self) {
        if self.session.vault.is_none() {
            return;
        }
        let now = self.adapters.clock.wall();
        match now.checked_sub(self.session.last_activity) {
            Some(idle) if idle < IDLE_LIMIT => return,
            Some(_) => tracing::info!(
                target: LOG_TARGET,
                event_name = "session.auto_lock",
                reason = "idle",
                "Bloqueo automático por inactividad"
            ),
            // El reloj del sistema retrocedió: no se puede medir la inactividad.
            None => tracing::warn!(
                target: LOG_TARGET,
                event_name = "session.auto_lock",
                reason = "clock",
                "Bloqueo automático: el reloj del sistema retrocedió"
            ),
        }
        self.lock();
    }
    /// Comprueba la inactividad y exige el almacén abierto.
    fn require_open(&mut self) -> Result<(), Failure> {
        self.check_time();
        if self.session.vault.is_none() {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "session.guard_denied",
                reason = "locked",
                "Acción denegada: el almacén está bloqueado"
            );
            return Err(locked());
        }
        Ok(())
    }
    /// El almacén abierto, tras comprobar la inactividad.
    pub(super) fn vault(&mut self) -> Result<&mut dyn CaseStore, Failure> {
        self.require_open()?;
        match self.session.vault.as_deref_mut() {
            Some(store) => Ok(store),
            None => Err(locked()),
        }
    }
    /// Puertos de un caso de uso de intercambio, con el almacén abierto.
    pub(super) fn exchange(&mut self) -> Result<Exchange<'_>, Failure> {
        self.require_open()?;
        match self.session.vault.as_deref_mut() {
            Some(store) => Ok(Exchange {
                store,
                files: &*self.adapters.files,
                clock: &*self.adapters.clock,
            }),
            None => Err(locked()),
        }
    }
    /// Exige el almacén abierto y que la acción sea del modo en uso.
    pub(super) fn role(&mut self, mode: DesktopMode) -> Result<(), Failure> {
        self.require_open()?;
        if self.session.mode != Some(mode) {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "session.guard_denied",
                reason = "wrong_mode",
                "Acción denegada: pertenece al otro modo"
            );
            return Err(fail(UI_MODE, Refusal::OtherMode));
        }
        Ok(())
    }
    /// Identificador del expediente abierto.
    pub(super) fn id(&self) -> Result<String, Failure> {
        self.focus
            .current
            .clone()
            .ok_or_else(|| fail(UI_STATE, Refusal::NoCase))
    }
    /// Canjea el tique: vale una vez, para la vista que se revisó y a tiempo.
    pub(super) fn ticket(&mut self, id: &str) -> Result<Pending, Failure> {
        let now = self.adapters.clock.wall();
        let reason = match self.focus.ticket.take() {
            None => "missing",
            Some(ticket) if ticket.id != id => "mismatch",
            Some(ticket) if ticket.expired(now) => "expired",
            Some(ticket) => return Ok(ticket.pending),
        };
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "consent.ticket_rejected",
            reason,
            "Vista de consentimiento rechazada; hay que revisarla de nuevo"
        );
        Err(fail(UI_TICKET, Refusal::ReviewSelection))
    }
    /// Enseña la vista de consentimiento y guarda lo que queda por decidir.
    pub(super) fn show_ticket(&mut self, pending: Pending, mut view: PreviewView) {
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "consent.ticket_issued",
            purpose = pending.purpose().token(),
            "Vista de consentimiento emitida"
        );
        let id = ids::ticket_id();
        view.id = id.clone();
        self.focus.ticket = Some(Ticket {
            id,
            created: self.adapters.clock.wall(),
            pending,
        });
        self.display.screen = Screen::Preview { preview: view };
    }
}
