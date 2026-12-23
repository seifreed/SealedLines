//! Sesión: modo elegido, almacén abierto, inactividad, guardas de acceso y el
//! tique que ata cada decisión a la vista de consentimiento que se revisó.
use super::{
    LOG_TARGET,
    action::{DesktopMode, mode_token},
    controller::Controller,
    failure::{Failure, UI_LOCKED, UI_MODE, UI_STATE, UI_TICKET, fail, no_mode},
    view::{PreviewView, Screen},
};
use crate::{SourceCase, SourcePreview, store::duress, store::vault::Vault};
use std::{
    path::PathBuf,
    time::{Duration, SystemTime},
};

/// Sin actividad de la persona durante este tiempo, el almacén se bloquea.
const IDLE_LIMIT: Duration = Duration::from_secs(300);
/// Una vista de consentimiento deja de valer pasado este tiempo.
const TICKET_LIFETIME: Duration = Duration::from_secs(120);

/// Única lectura del reloj del controlador.
fn now() -> SystemTime {
    SystemTime::now()
}

pub(super) struct Session {
    pub(super) root: PathBuf,
    pub(super) mode: Option<DesktopMode>,
    pub(super) vault: Option<Vault>,
    pub(super) last_activity: SystemTime,
}
impl Session {
    pub(super) fn new(root: PathBuf) -> Self {
        Self {
            root,
            mode: None,
            vault: None,
            last_activity: now(),
        }
    }
    /// Ruta del almacén del modo elegido.
    pub(super) fn path(&self) -> Result<PathBuf, Failure> {
        Ok(self
            .root
            .join(duress::store_name(self.mode.ok_or_else(no_mode)?.core())))
    }
    /// Anota que la persona acaba de hacer algo.
    pub(super) fn touch(&mut self) {
        self.last_activity = now();
    }
    pub(super) fn mode_token(&self) -> &'static str {
        mode_token(self.mode)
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
    Delivery {
        id: String,
        bytes: Vec<u8>,
        initial: bool,
    },
    Retry {
        id: String,
        operation: String,
    },
}
impl Pending {
    fn purpose(&self) -> &'static str {
        match self {
            Self::Initial { .. } => "initial",
            Self::Grant { .. } => "grant",
            Self::Delivery { .. } => "delivery",
            Self::Retry { .. } => "retry",
        }
    }
}
pub(super) struct Ticket {
    id: String,
    pub(super) created: SystemTime,
    pending: Pending,
}
impl Ticket {
    fn expired(&self) -> bool {
        now()
            .duration_since(self.created)
            .map_or(true, |age| age >= TICKET_LIFETIME)
    }
}
/// Expediente abierto y vista de consentimiento en curso.
#[derive(Default)]
pub(super) struct Focus {
    pub(super) current: Option<String>,
    pub(super) ticket: Option<Ticket>,
}

impl Controller {
    pub(super) fn check_time(&mut self) {
        if self.session.vault.is_none() {
            return;
        }
        match now().duration_since(self.session.last_activity) {
            Ok(idle) if idle < IDLE_LIMIT => return,
            Ok(_) => tracing::info!(
                target: LOG_TARGET,
                event_name = "session.auto_lock",
                reason = "idle",
                "Bloqueo automático por inactividad"
            ),
            // El reloj del sistema retrocedió: no se puede medir la inactividad.
            Err(_) => tracing::warn!(
                target: LOG_TARGET,
                event_name = "session.auto_lock",
                reason = "clock",
                "Bloqueo automático: el reloj del sistema retrocedió"
            ),
        }
        self.lock();
    }
    /// El almacén abierto, tras comprobar la inactividad.
    pub(super) fn vault(&mut self) -> Result<&mut Vault, Failure> {
        self.check_time();
        if self.session.vault.is_none() {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "session.guard_denied",
                reason = "locked",
                "Acción denegada: el almacén está bloqueado"
            );
        }
        self.session
            .vault
            .as_mut()
            .ok_or_else(|| fail(UI_LOCKED, "Desbloquea el almacén"))
    }
    /// Exige el almacén abierto y que la acción sea del modo en uso.
    pub(super) fn role(&mut self, mode: DesktopMode) -> Result<(), Failure> {
        self.vault()?;
        if self.session.mode != Some(mode) {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "session.guard_denied",
                reason = "wrong_mode",
                "Acción denegada: pertenece al otro modo"
            );
            return Err(fail(UI_MODE, "Esta operación pertenece al otro modo"));
        }
        Ok(())
    }
    /// Identificador del expediente abierto.
    pub(super) fn id(&self) -> Result<String, Failure> {
        self.focus
            .current
            .clone()
            .ok_or_else(|| fail(UI_STATE, "Abre un expediente"))
    }
    /// Canjea el tique: vale una vez, para la vista que se revisó y a tiempo.
    pub(super) fn ticket(&mut self, id: &str) -> Result<Pending, Failure> {
        let reason = match self.focus.ticket.take() {
            None => "missing",
            Some(ticket) if ticket.id != id => "mismatch",
            Some(ticket) if ticket.expired() => "expired",
            Some(ticket) => return Ok(ticket.pending),
        };
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "consent.ticket_rejected",
            reason,
            "Vista de consentimiento rechazada; hay que revisarla de nuevo"
        );
        Err(fail(UI_TICKET, "Vuelve a revisar la selección"))
    }
    /// Enseña la vista de consentimiento y guarda lo que queda por decidir.
    pub(super) fn show_ticket(&mut self, pending: Pending, mut view: PreviewView) {
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "consent.ticket_issued",
            purpose = pending.purpose(),
            "Vista de consentimiento emitida"
        );
        let id = uuid::Uuid::new_v4().to_string();
        view.id = id.clone();
        self.focus.ticket = Some(Ticket {
            id,
            created: now(),
            pending,
        });
        self.display.screen = Screen::Preview { preview: view };
    }
}
